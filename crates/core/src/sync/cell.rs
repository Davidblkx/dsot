//! The unit of replication: one column of one row, with its timestamp.

use data_encoding::HEXLOWER;
use serde::{Deserialize, Serialize};

use super::{Hlc, SyncError};
use crate::model::EntityId;

const TAG_NULL: u8 = 0;
const TAG_INT: u8 = 1;
const TAG_REAL: u8 = 2;
const TAG_TEXT: u8 = 3;
const TAG_BLOB: u8 = 4;

/// Scalar stored in a cell.
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl CellValue {
    /// Canonical bytes, identical on disk, on the wire and in hashes.
    pub fn encode(&self) -> Result<Vec<u8>, SyncError> {
        let (tag, payload): (u8, &[u8]) = match self {
            Self::Null => (TAG_NULL, &[]),
            Self::Int(value) => (TAG_INT, &value.to_be_bytes()),
            Self::Real(value) if value.is_nan() => {
                return Err(SyncError::InvalidCellValue("NaN is not supported".into()));
            }
            // Adding +0.0 turns -0.0 into +0.0 and leaves everything else as is.
            Self::Real(value) => (TAG_REAL, &(value + 0.0).to_be_bytes()),
            Self::Text(value) => (TAG_TEXT, value.as_bytes()),
            Self::Blob(value) => (TAG_BLOB, value),
        };
        let mut bytes = Vec::with_capacity(1 + payload.len());
        bytes.push(tag);
        bytes.extend_from_slice(payload);
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SyncError> {
        let invalid = |reason: &str| SyncError::InvalidCellValue(reason.to_string());
        let (tag, payload) = bytes.split_first().ok_or_else(|| invalid("empty value"))?;
        let fixed = || <[u8; 8]>::try_from(payload).map_err(|_| invalid("expected 8 bytes"));
        match *tag {
            TAG_NULL if payload.is_empty() => Ok(Self::Null),
            TAG_NULL => Err(invalid("null with payload")),
            TAG_INT => Ok(Self::Int(i64::from_be_bytes(fixed()?))),
            TAG_REAL => {
                let value = f64::from_be_bytes(fixed()?);
                if value.is_nan() {
                    return Err(invalid("NaN is not supported"));
                }
                Ok(Self::Real(value + 0.0))
            }
            TAG_TEXT => String::from_utf8(payload.to_vec())
                .map(Self::Text)
                .map_err(|_| invalid("text is not UTF-8")),
            TAG_BLOB => Ok(Self::Blob(payload.to_vec())),
            other => Err(invalid(&format!("unknown tag {other}"))),
        }
    }
}

// Serialized as hex of the canonical bytes: exact for floats and compact for
// blobs in any self-describing format.
impl Serialize for CellValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let bytes = self.encode().map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&HEXLOWER.encode(&bytes))
    }
}

impl<'de> Deserialize<'de> for CellValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = HEXLOWER
            .decode(text.as_bytes())
            .map_err(serde::de::Error::custom)?;
        Self::decode(&bytes).map_err(serde::de::Error::custom)
    }
}

/// Column marking a row as deleted (`Int(1)`).
pub const DELETED_COLUMN: &str = "_deleted";

/// Latest value of one column of one row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncCell {
    pub table_name: String,
    pub row_id: EntityId,
    pub col_name: String,
    pub value: CellValue,
    pub hlc: Hlc,
}

impl SyncCell {
    /// Hash over every field, length-prefixed so boundaries are unambiguous.
    pub fn cell_hash(&self) -> Result<[u8; 32], SyncError> {
        let mut hasher = blake3::Hasher::new();
        let row_id = self.row_id.as_uuid();
        let hlc = self.hlc.to_string();
        let value = self.value.encode()?;
        for field in [
            self.table_name.as_bytes(),
            row_id.as_bytes(),
            self.col_name.as_bytes(),
            hlc.as_bytes(),
            &value,
        ] {
            hasher.update(&(field.len() as u64).to_be_bytes());
            hasher.update(field);
        }
        Ok(*hasher.finalize().as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::NodeId;

    fn cell() -> SyncCell {
        SyncCell {
            table_name: "artists".into(),
            row_id: EntityId::new(),
            col_name: "name".into(),
            value: CellValue::Text("Pink Floyd".into()),
            hlc: Hlc {
                ts_ms: 1,
                counter: 0,
                node_id: NodeId::new([1; 8]),
            },
        }
    }

    #[test]
    fn values_round_trip() {
        for value in [
            CellValue::Null,
            CellValue::Int(i64::MIN),
            CellValue::Real(0.1 + 0.2),
            CellValue::Text("Björk".into()),
            CellValue::Text(String::new()),
            CellValue::Blob(vec![0, 255]),
        ] {
            assert_eq!(CellValue::decode(&value.encode().unwrap()).unwrap(), value);
            let json = serde_json::to_string(&value).unwrap();
            assert_eq!(serde_json::from_str::<CellValue>(&json).unwrap(), value);
        }
    }

    #[test]
    fn reals_are_canonical() {
        assert_eq!(
            CellValue::Real(-0.0).encode().unwrap(),
            CellValue::Real(0.0).encode().unwrap()
        );
        assert!(CellValue::Real(f64::NAN).encode().is_err());
        let mut nan = vec![TAG_REAL];
        nan.extend_from_slice(&f64::NAN.to_be_bytes());
        assert!(CellValue::decode(&nan).is_err());
    }

    #[test]
    fn malformed_values_are_rejected() {
        for bytes in [&[][..], &[0, 1], &[1, 0, 0], &[2, 0], &[3, 0xff], &[9]] {
            assert!(CellValue::decode(bytes).is_err(), "{bytes:?}");
        }
    }

    #[test]
    fn hash_covers_every_field() {
        let base = cell();
        let hash = base.cell_hash().unwrap();
        assert_eq!(hash, base.cell_hash().unwrap());

        let edits: [fn(&mut SyncCell); 6] = [
            |c| c.table_name = "artist".into(),
            |c| c.row_id = EntityId::new(),
            |c| c.col_name = "sort_name".into(),
            |c| c.value = CellValue::Blob(b"Pink Floyd".to_vec()),
            |c| c.hlc.counter = 1,
            |c| {
                c.table_name = "artistsn".into();
                c.col_name = "ame".into();
            },
        ];
        for edit in edits {
            let mut changed = base.clone();
            edit(&mut changed);
            assert_ne!(changed.cell_hash().unwrap(), hash);
        }
    }
}
