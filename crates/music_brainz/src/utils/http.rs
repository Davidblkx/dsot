use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};

use reqwest::header::USER_AGENT;
use tokio::sync::Mutex;

use crate::error::{MusicBrainzError, Result};

/// MusicBrainz enforces a maximum average rate of 1 request per second per IP/User-Agent.
/// See: <https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting>
const DEFAULT_MIN_INTERVAL: Duration = Duration::from_secs(1);

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static RATE_LIMITER: LazyLock<RateLimiter> =
    LazyLock::new(|| RateLimiter::new(DEFAULT_MIN_INTERVAL));

/// Simple async rate limiter ensuring consecutive requests are spaced by at least `min_interval`.
pub(crate) struct RateLimiter {
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl RateLimiter {
    pub(crate) fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_request: Mutex::new(None),
        }
    }

    pub(crate) async fn wait(&self) {
        let mut last = self.last_request.lock().await;
        if let Some(prev) = *last {
            let elapsed = prev.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }
}

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(reqwest::Client::new)
}

/// Perform a rate-limited GET request to the MusicBrainz API and return the response body text.
pub(crate) async fn get_text(url: url::Url) -> Result<String> {
    let user_agent = crate::utils::user_agent::get_user_agent()?;
    log::trace!("User agent: {}", user_agent);
    log::debug!("Request URL: {}", url);

    RATE_LIMITER.wait().await;

    let response = http_client()
        .get(url)
        .header(USER_AGENT, user_agent)
        .send()
        .await?;

    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(MusicBrainzError::HttpStatus {
            status: status.as_u16(),
            body,
        });
    }

    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rate_limiter_spaces_consecutive_calls() {
        let interval = Duration::from_millis(50);
        let limiter = RateLimiter::new(interval);

        let start = Instant::now();
        limiter.wait().await;
        let first_elapsed = start.elapsed();
        assert!(
            first_elapsed < interval,
            "first call should proceed immediately, took {:?}",
            first_elapsed
        );

        limiter.wait().await;
        let total_elapsed = start.elapsed();
        assert!(
            total_elapsed >= interval,
            "second call should wait at least {:?}, only elapsed {:?}",
            interval,
            total_elapsed
        );
    }
}
