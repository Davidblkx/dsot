//! Requests to the web services of catalogs: paced, and repeated when a
//! service is too busy.

use std::time::Duration;

use reqwest::header::{HeaderMap, RETRY_AFTER};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::Mutex;
use tokio::time::Instant;
use url::Url;

use crate::error::{DsotError, Result};

/// A server that stopped answering must not block its caller forever.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Longest wait a server can ask for, in seconds.
const MAX_RETRY_AFTER: u32 = 60;

/// How often a service is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestPolicy {
    /// Least time between two requests.
    pub interval: Duration,
    pub max_retries: u32,
    /// Wait before the first retry; doubled for each further one.
    pub backoff: Duration,
    /// Unit of the waits a server asks for.
    pub second: Duration,
}

impl RequestPolicy {
    pub(super) const fn every(interval: Duration) -> Self {
        Self {
            interval,
            max_retries: 3,
            backoff: Duration::from_secs(1),
            second: Duration::from_secs(1),
        }
    }

    /// Without noticeable waits, for tests with a local server.
    pub const fn immediate() -> Self {
        Self {
            interval: Duration::ZERO,
            max_retries: 3,
            backoff: Duration::from_millis(1),
            second: Duration::from_millis(1),
        }
    }
}

/// What a response means.
pub(super) enum Reply {
    Data,
    Missing,
    /// Worth another try.
    Busy(String),
    Failed(String),
}

pub(super) struct ApiClient {
    provider: &'static str,
    client: reqwest::Client,
    headers: HeaderMap,
    policy: RequestPolicy,
    /// Finds errors in the body of a response that claims to be fine.
    inspect: fn(&Value) -> Reply,
    /// When the next request may be sent.
    next: Mutex<Option<Instant>>,
}

impl ApiClient {
    pub(super) fn new(
        provider: &'static str,
        headers: HeaderMap,
        policy: RequestPolicy,
        inspect: fn(&Value) -> Reply,
    ) -> Self {
        Self {
            provider,
            client: reqwest::Client::new(),
            headers,
            policy,
            inspect,
            next: Mutex::new(None),
        }
    }

    pub(super) fn set_policy(&mut self, policy: RequestPolicy) {
        self.policy = policy;
    }

    pub(super) fn error(&self, message: impl ToString) -> DsotError {
        DsotError::Catalog {
            provider: self.provider.to_string(),
            message: message.to_string(),
        }
    }

    /// `None` if the service does not have it.
    pub(super) async fn get<T: DeserializeOwned>(&self, url: Url) -> Result<Option<T>> {
        let mut attempt = 0;
        loop {
            let (reply, body, retry_after) = self.send(url.clone()).await?;
            let problem = match reply {
                Reply::Data => {
                    let parsed = serde_json::from_value(body);
                    let unexpected = |e| self.error(format!("unexpected response: {e}"));
                    return parsed.map(Some).map_err(unexpected);
                }
                Reply::Missing => return Ok(None),
                Reply::Failed(message) => return Err(self.error(message)),
                Reply::Busy(problem) => problem,
            };
            if attempt >= self.policy.max_retries {
                return Err(self.error(problem));
            }
            let delay = match retry_after {
                Some(seconds) => self.policy.second * seconds.min(MAX_RETRY_AFTER),
                None => self.policy.backoff * 2_u32.saturating_pow(attempt),
            };
            attempt += 1;
            log::info!(
                "{} is busy ({problem}); retry {attempt} in {delay:?}",
                self.provider
            );
            tokio::time::sleep(delay).await;
        }
    }

    async fn send(&self, url: Url) -> Result<(Reply, Value, Option<u32>)> {
        self.wait_for_turn().await;
        log::debug!("{} request: {url}", self.provider);
        let request = self.client.get(url).timeout(TIMEOUT);
        let response = request.headers(self.headers.clone()).send().await;
        let response = response.map_err(|e| self.error(describe(&e)))?;
        let status = response.status();
        let number = |name: &str| -> Option<u32> {
            let value = response.headers().get(name)?;
            value.to_str().ok()?.trim().parse().ok()
        };
        let retry_after = number(RETRY_AFTER.as_str());
        let is_used_up = number("x-discogs-ratelimit-remaining") == Some(0);
        let body = response.text().await;
        let body = body.map_err(|e| self.error(describe(&e)))?;
        if is_used_up {
            // The limit is for any 60 seconds, so soon there is room again.
            *self.next.lock().await = Some(Instant::now() + self.policy.second * 5);
        }
        let json = serde_json::from_str(&body);
        let reply = match (status.as_u16(), &json) {
            (404, _) => Reply::Missing,
            (429 | 500.., _) => Reply::Busy(format!("HTTP {status}")),
            (401 | 403, _) => Reply::Failed(format!("access denied (HTTP {status})")),
            (200..300, Ok(json)) => (self.inspect)(json),
            (200..300, Err(error)) => Reply::Failed(format!("unexpected response: {error}")),
            _ => Reply::Failed(format!("HTTP {status}")),
        };
        Ok((reply, json.unwrap_or_default(), retry_after))
    }

    async fn wait_for_turn(&self) {
        let mut next = self.next.lock().await;
        if let Some(time) = *next {
            tokio::time::sleep_until(time).await;
        }
        *next = Some(Instant::now() + self.policy.interval);
    }
}

/// The error with its cause, which alone says what went wrong.
pub(crate) fn describe(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    text
}

/// The address of a resource below a base URL.
pub(super) fn endpoint(base: &str, path: &str, query: &[(&str, &str)]) -> Result<Url> {
    let text = format!("{}{path}", base.trim_end_matches('/'));
    let invalid = |e| DsotError::Network(format!("\"{text}\" is not a valid URL: {e}"));
    let mut url = Url::parse(&text).map_err(invalid)?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(url)
}

/// Ids of these catalogs are numbers. Anything else could change the request.
pub(super) fn numeric_id<'a>(provider: &str, id: &'a str) -> Result<&'a str> {
    let id = id.trim();
    if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(id);
    }
    let message = format!("\"{id}\" is not a {provider} release id, which is a number");
    Err(DsotError::InvalidId(message))
}
