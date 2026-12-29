//! AWS Signature Version 4 for requests without a query string.

use std::time::{SystemTime, UNIX_EPOCH};

use data_encoding::HEXLOWER;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::sync::civil_from_days;

pub(super) const EMPTY_SHA256: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub(super) struct SigningKey<'a> {
    pub(super) key_id: &'a str,
    pub(super) secret: &'a str,
    pub(super) region: &'a str,
}

pub(super) struct Request<'a> {
    pub(super) method: &'a str,
    /// Percent-encoded exactly as sent.
    pub(super) path: &'a str,
    /// Lowercase names in alphabetical order.
    pub(super) headers: &'a [(&'a str, &'a str)],
    pub(super) payload_sha256: &'a str,
    /// See [`timestamp`].
    pub(super) timestamp: &'a str,
}

/// `YYYYMMDDTHHMMSSZ`
pub(super) fn timestamp(time: SystemTime) -> String {
    let seconds = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (year, month, day) = civil_from_days(seconds / 86_400);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

/// Value of the `Authorization` header.
pub(super) fn authorize(key: &SigningKey<'_>, request: &Request<'_>) -> String {
    let date = request.timestamp.get(..8).unwrap_or_default();
    let scope = format!("{date}/{}/s3/aws4_request", key.region);
    let names: Vec<_> = request.headers.iter().map(|(name, _)| *name).collect();
    let names = names.join(";");
    let headers: String = request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}:{}\n", value.trim()))
        .collect();
    let canonical = format!(
        "{}\n{}\n\n{headers}\n{names}\n{}",
        request.method, request.path, request.payload_sha256
    );
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        request.timestamp,
        HEXLOWER.encode(&Sha256::digest(canonical.as_bytes()))
    );
    let secret = format!("AWS4{}", key.secret);
    let signing_key = [date, key.region, "s3", "aws4_request"]
        .iter()
        .fold(secret.into_bytes(), |key, part| hmac(&key, part.as_bytes()));
    let signature = HEXLOWER.encode(&hmac(&signing_key, to_sign.as_bytes()));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={names}, Signature={signature}",
        key.key_id
    )
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    // HMAC hashes keys longer than a block and pads shorter ones with zeros.
    let mut block = hmac::digest::Key::<Hmac<Sha256>>::default();
    if key.len() > block.len() {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut mac = <Hmac<Sha256> as KeyInit>::new(&block);
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const KEY: SigningKey<'_> = SigningKey {
        key_id: "AKIAIOSFODNN7EXAMPLE",
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        region: "us-east-1",
    };

    /// "GET Object" example of the AWS documentation.
    #[test]
    fn matches_the_documented_example() {
        let authorization = authorize(
            &KEY,
            &Request {
                method: "GET",
                path: "/test.txt",
                headers: &[
                    ("host", "examplebucket.s3.amazonaws.com"),
                    ("range", "bytes=0-9"),
                    ("x-amz-content-sha256", EMPTY_SHA256),
                    ("x-amz-date", "20130524T000000Z"),
                ],
                payload_sha256: EMPTY_SHA256,
                timestamp: "20130524T000000Z",
            },
        );
        assert_eq!(
            authorization,
            "AWS4-HMAC-SHA256 \
             Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn timestamps_are_utc() {
        let time = UNIX_EPOCH + Duration::from_secs(1_369_353_600 + 3 * 3600 + 25 * 60 + 9);
        assert_eq!(timestamp(time), "20130524T032509Z");
    }

    /// Test cases 1, 2 and 6 of RFC 4231.
    #[test]
    fn hmac_accepts_keys_of_any_length() {
        let hex = |key: &[u8], data: &[u8]| HEXLOWER.encode(&hmac(key, data))[..16].to_string();
        assert_eq!(hex(&[0x0b; 20], b"Hi There"), "b0344c61d8db3853");
        let data = b"what do ya want for nothing?";
        assert_eq!(hex(b"Jefe", data), "5bdcc146bf60754e");
        let data = b"Test Using Larger Than Block-Size Key - Hash Key First";
        assert_eq!(hex(&[0xaa; 131], data), "60e431591ee0b67f");
    }
}
