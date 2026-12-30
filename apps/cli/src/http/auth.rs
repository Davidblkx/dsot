//! Who may use the HTTP API: one password, sessions and API tokens.
//!
//! Everything is local to this device. Hashes are kept in `http_auth.json`,
//! never in the database, and sessions only in memory.

mod crypto;
mod store;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use data_encoding::HEXLOWER;
use serde::Serialize;
use subtle::ConstantTimeEq;
use thiserror::Error;
use uuid::Uuid;

use crypto::{Digest, digest, hash_password, random_token, verify_password};
use store::AuthStore;
pub use store::{AuthFile, StoredApiToken};

pub const PASSWORD_VARIABLE: &str = "DSOT_HTTP_PASSWORD";
pub const SESSION_SECONDS: u64 = 7 * 24 * 60 * 60;
const TOKEN_PREFIX: &str = "dsot_tok_";
/// How exactly the last use of a token is recorded.
const LAST_USED_STEP_MS: i64 = 60_000;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("a password or an API token is set already; use `dsot http set-password`")]
    AlreadyConfigured,
    #[error("the password needs at least {} characters", crypto::MIN_PASSWORD_LEN)]
    WeakPassword,
    #[error("{0}")]
    InvalidToken(String),
    #[error("cannot access {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{} is damaged: {message}", path.display())]
    Damaged { path: PathBuf, message: String },
    #[error("cannot secure the password: {0}")]
    Crypto(String),
}

type Result<T> = std::result::Result<T, AuthError>;

/// An API token without its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiTokenSummary {
    pub id: Uuid,
    pub name: String,
    pub created_at_ms: i64,
    pub last_used_ms: Option<i64>,
}

impl From<&StoredApiToken> for ApiTokenSummary {
    fn from(token: &StoredApiToken) -> Self {
        Self {
            id: token.id,
            name: token.name.clone(),
            created_at_ms: token.created_at_ms,
            last_used_ms: token.last_used_ms,
        }
    }
}

struct Session {
    expires: Instant,
    /// Of the password it was created with: another one ends the session, even
    /// if it was set by another process.
    password: Digest,
}

pub struct AuthState {
    store: AuthStore,
    sessions: Mutex<HashMap<Digest, Session>>,
}

impl AuthState {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            store: AuthStore::new(data_dir),
            sessions: Mutex::default(),
        }
    }

    /// Whether nobody can log in because nothing is configured.
    pub fn is_setup_required(&self) -> Result<bool> {
        Ok(is_unconfigured(&self.store.load()?))
    }

    /// Set the very first password and log in.
    pub fn setup_password(&self, password: &str) -> Result<String> {
        if !self.is_setup_required()? {
            return Err(AuthError::AlreadyConfigured);
        }
        let hash = hash_password(password)?;
        self.store.update(|file| {
            // Somebody else may have been faster.
            if !is_unconfigured(file) {
                return Err(AuthError::AlreadyConfigured);
            }
            file.password_hash = Some(hash.clone());
            Ok(())
        })?;
        self.create_session(&hash)
    }

    /// Replace the password. This ends all sessions.
    pub fn set_password(&self, password: &str) -> Result<()> {
        let hash = hash_password(password)?;
        self.store.update(|file| {
            file.password_hash = Some(hash);
            Ok(())
        })
    }

    /// Use a password from the environment, unless one was set before: it may
    /// have been changed since. Returns whether it was used.
    pub fn bootstrap(&self, password: Option<&str>) -> Result<bool> {
        let Some(password) = password.filter(|password| !password.is_empty()) else {
            return Ok(false);
        };
        if self.store.load()?.password_hash.is_some() {
            log::info!("{PASSWORD_VARIABLE} is ignored because a password is set already");
            return Ok(false);
        }
        self.set_password(password)?;
        Ok(true)
    }

    /// Start a session if the password is right.
    pub fn login(&self, password: &str) -> Result<Option<String>> {
        let Some(hash) = self.store.load()?.password_hash else {
            return Ok(None);
        };
        if !verify_password(password, &hash)? {
            return Ok(None);
        }
        self.create_session(&hash).map(Some)
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<Digest, Session>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn create_session(&self, password_hash: &str) -> Result<String> {
        let token = random_token()?;
        let now = Instant::now();
        let mut sessions = self.sessions();
        sessions.retain(|_, session| session.expires > now);
        let session = Session {
            expires: now + Duration::from_secs(SESSION_SECONDS),
            password: digest(password_hash),
        };
        sessions.insert(digest(&token), session);
        Ok(token)
    }

    /// Check a session and prolong it.
    pub fn verify_session(&self, token: &str) -> Result<bool> {
        self.verify_session_at(token, Instant::now())
    }

    fn verify_session_at(&self, token: &str, now: Instant) -> Result<bool> {
        let current = self.store.load()?.password_hash;
        let key = digest(token);
        let mut sessions = self.sessions();
        let Some(session) = sessions.get_mut(&key) else {
            return Ok(false);
        };
        let is_current = current.is_some_and(|hash| digest(&hash) == session.password);
        if session.expires <= now || !is_current {
            sessions.remove(&key);
            return Ok(false);
        }
        session.expires = now + Duration::from_secs(SESSION_SECONDS);
        Ok(true)
    }

    pub fn revoke_session(&self, token: &str) {
        self.sessions().remove(&digest(token));
    }

    /// Returns the token itself, which cannot be shown again.
    pub fn create_token(&self, name: &str) -> Result<(ApiTokenSummary, String)> {
        let name = name.trim();
        if name.is_empty() {
            let message = "an API token needs a name".to_string();
            return Err(AuthError::InvalidToken(message));
        }
        let token = format!("{TOKEN_PREFIX}{}", random_token()?);
        let stored = StoredApiToken {
            id: Uuid::new_v4(),
            name: name.to_string(),
            hash: HEXLOWER.encode(&digest(&token)),
            created_at_ms: now_ms(),
            last_used_ms: None,
        };
        let summary = ApiTokenSummary::from(&stored);
        self.store.update(|file| {
            if file.api_tokens.iter().any(|token| token.name == name) {
                let message = format!("there is an API token named \"{name}\" already");
                return Err(AuthError::InvalidToken(message));
            }
            file.api_tokens.push(stored);
            Ok(())
        })?;
        Ok((summary, token))
    }

    pub fn list_tokens(&self) -> Result<Vec<ApiTokenSummary>> {
        let tokens = self.store.load()?.api_tokens;
        Ok(tokens.iter().map(ApiTokenSummary::from).collect())
    }

    /// Returns whether there was such a token.
    pub fn revoke_token(&self, id_or_name: &str) -> Result<bool> {
        self.store.update(|file| {
            let count = file.api_tokens.len();
            file.api_tokens
                .retain(|token| token.name != id_or_name && token.id.to_string() != id_or_name);
            Ok(file.api_tokens.len() < count)
        })
    }

    pub fn verify_bearer(&self, token: &str) -> Result<bool> {
        if !token.starts_with(TOKEN_PREFIX) {
            return Ok(false);
        }
        let wanted = digest(token);
        let mut found = None;
        for stored in &self.store.load()?.api_tokens {
            let hash = HEXLOWER.decode(stored.hash.as_bytes()).unwrap_or_default();
            if bool::from(hash.as_slice().ct_eq(&wanted)) {
                found = Some((stored.id, stored.last_used_ms));
            }
        }
        let Some((id, last_used)) = found else {
            return Ok(false);
        };
        let now = now_ms();
        if last_used.is_none_or(|last| now - last >= LAST_USED_STEP_MS) {
            self.store.update(|file| {
                let token = file.api_tokens.iter_mut().find(|token| token.id == id);
                if let Some(token) = token {
                    token.last_used_ms = Some(now);
                }
                Ok(())
            })?;
        }
        Ok(true)
    }
}

fn is_unconfigured(file: &AuthFile) -> bool {
    file.password_hash.is_none() && file.api_tokens.is_empty()
}

fn now_ms() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| i64::try_from(now.as_millis()).unwrap_or(i64::MAX))
}

/// Without a login, only this machine may connect.
pub fn validate_bind_policy(
    bind: SocketAddr,
    auth_required: bool,
    allow_insecure_no_auth: bool,
) -> anyhow::Result<()> {
    if bind.ip().is_loopback() || auth_required || allow_insecure_no_auth {
        return Ok(());
    }
    anyhow::bail!(
        "refusing to let everybody who can reach {bind} control this library; \
         set `http.auth_required = true`, or pass --allow-insecure-no-auth"
    )
}

#[cfg(test)]
mod tests;
