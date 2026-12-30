//! Hashes and random values.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use data_encoding::HEXLOWER;

use super::{AuthError, Result};

pub(super) const MIN_PASSWORD_LEN: usize = 8;
pub(super) type Digest = [u8; 32];

/// Argon2id with the parameters recommended by OWASP.
fn argon2() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

fn crypto(error: impl std::fmt::Display) -> AuthError {
    AuthError::Crypto(error.to_string())
}

pub(super) fn hash_password(password: &str) -> Result<String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(AuthError::WeakPassword);
    }
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(crypto)?;
    let salt = SaltString::encode_b64(&salt).map_err(crypto)?;
    let hash = argon2().hash_password(password.as_bytes(), &salt);
    Ok(hash.map_err(crypto)?.to_string())
}

pub(super) fn verify_password(password: &str, hash: &str) -> Result<bool> {
    let hash = PasswordHash::new(hash).map_err(crypto)?;
    let result = argon2().verify_password(password.as_bytes(), &hash);
    Ok(result.is_ok())
}

pub(super) fn random_token() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(crypto)?;
    Ok(HEXLOWER.encode(&bytes))
}

pub(super) fn digest(text: &str) -> Digest {
    blake3::hash(text.as_bytes()).into()
}
