//! Persistent device identity.

use std::fs;
use std::io::Write;
use std::path::Path;

use data_encoding::HEXLOWER;
use iroh::{EndpointId, SecretKey};

use crate::error::{DsotError, Result};
use crate::storage::{DataDirLock, DsotStore};
use crate::sync::NodeId;

const KEY_FILE: &str = "device.key";

/// Ed25519 key pair identifying this device to its peers.
#[derive(Debug, Clone)]
pub struct DeviceIdentity {
    secret: SecretKey,
}

impl DeviceIdentity {
    /// Load `<data_dir>/device.key`, creating it on first use.
    pub fn load_or_create(data_dir: &Path) -> Result<Self> {
        let path = data_dir.join(KEY_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).ok_or_else(|| DsotError::InvalidDeviceKey {
                path,
                message: "expected 64 hexadecimal digits".to_string(),
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let secret = SecretKey::generate();
                write_private(&path, &HEXLOWER.encode(&secret.to_bytes()))
                    .map_err(DsotError::io(&path))?;
                Ok(Self { secret })
            }
            Err(source) => Err(DsotError::Io { path, source }),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let bytes = HEXLOWER.decode(text.trim().as_bytes()).ok()?;
        let bytes: [u8; 32] = bytes.try_into().ok()?;
        Some(Self {
            secret: SecretKey::from_bytes(&bytes),
        })
    }

    pub fn endpoint_id(&self) -> EndpointId {
        self.secret.public()
    }

    /// Clock identifier derived from the public key.
    pub fn node_id(&self) -> NodeId {
        NodeId::from_public_key_bytes(self.endpoint_id().as_bytes())
    }

    pub(super) fn secret_key(&self) -> SecretKey {
        self.secret.clone()
    }
}

/// Write through a temporary file, so a crash never leaves a partial key.
fn write_private(path: &Path, content: &str) -> std::io::Result<()> {
    let temporary = path.with_extension("key.tmp");
    if let Err(error) = fs::remove_file(&temporary)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&temporary)?;
    writeln!(file, "{content}")?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

/// Lock `data_dir` and open its identity and database, creating both on first
/// use.
pub fn open_device(data_dir: &Path) -> Result<(DeviceIdentity, DsotStore)> {
    let lock = DataDirLock::acquire(data_dir)?;
    let identity = DeviceIdentity::load_or_create(data_dir)?;
    let store = DsotStore::open_locked(lock, identity.node_id())?;
    Ok((identity, store))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_stable_and_private() {
        let dir = tempfile::tempdir().unwrap();
        let first = DeviceIdentity::load_or_create(dir.path()).unwrap();
        let second = DeviceIdentity::load_or_create(dir.path()).unwrap();
        assert_eq!(first.endpoint_id(), second.endpoint_id());
        assert_eq!(first.node_id(), second.node_id());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let metadata = fs::metadata(dir.path().join(KEY_FILE)).unwrap();
            assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn damaged_keys_are_reported_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(KEY_FILE);
        fs::write(&path, "nonsense").unwrap();
        assert!(matches!(
            DeviceIdentity::load_or_create(dir.path()),
            Err(DsotError::InvalidDeviceKey { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "nonsense");
    }
}
