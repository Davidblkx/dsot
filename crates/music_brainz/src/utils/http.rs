use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{RETRY_AFTER, USER_AGENT};
use tokio::sync::Mutex;

use crate::error::{MusicBrainzError, Result};

/// MusicBrainz enforces a maximum average rate of 1 request per second per IP/User-Agent.
/// A little more keeps us below it when requests arrive faster than they were sent.
/// See: <https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting>
const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(1100);

/// A server that stopped answering must not block its caller forever.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Longest wait a server can ask for with `Retry-After`.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);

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

/// When to repeat a request that the server was too busy for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RetryPolicy {
    pub(crate) max_retries: u32,
    /// Wait before the first retry; doubled for each further one.
    pub(crate) backoff: Duration,
    /// Unit of the `Retry-After` header.
    pub(crate) second: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            backoff: Duration::from_millis(1500),
            second: Duration::from_secs(1),
        }
    }
}

impl RetryPolicy {
    /// How long to wait after a failed attempt, or `None` to give up.
    fn delay(
        &self,
        status: StatusCode,
        attempt: u32,
        retry_after: Option<u32>,
    ) -> Option<Duration> {
        if !matches!(status.as_u16(), 429 | 503 | 509) || attempt >= self.max_retries {
            return None;
        }
        Some(match retry_after {
            Some(seconds) => self.second.saturating_mul(seconds).min(MAX_RETRY_AFTER),
            None => self.backoff.saturating_mul(2_u32.saturating_pow(attempt)),
        })
    }
}

fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        let client = reqwest::Client::builder().timeout(REQUEST_TIMEOUT);
        client.build().unwrap_or_default()
    })
}

/// Perform a rate-limited GET request to the MusicBrainz API and return the response body text.
///
/// Requests refused because of the load are repeated a few times.
pub(crate) async fn get_text(url: url::Url) -> Result<String> {
    let user_agent = crate::utils::user_agent::get_user_agent()?;
    log::trace!("User agent: {}", user_agent);
    get_with(url, &user_agent, &RATE_LIMITER, &RetryPolicy::default()).await
}

async fn get_with(
    url: url::Url,
    user_agent: &str,
    limiter: &RateLimiter,
    policy: &RetryPolicy,
) -> Result<String> {
    log::debug!("Request URL: {}", url);
    let mut attempt = 0;
    loop {
        limiter.wait().await;
        let response = http_client()
            .get(url.clone())
            .header(USER_AGENT, user_agent)
            .send()
            .await?;

        let status = response.status();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.trim().parse().ok());
        let body = response.text().await?;
        if status.is_success() {
            return Ok(body);
        }
        let Some(delay) = policy.delay(status, attempt, retry_after) else {
            return Err(MusicBrainzError::HttpStatus {
                status: status.as_u16(),
                body,
            });
        };
        attempt += 1;
        log::warn!("MusicBrainz is busy (HTTP {status}); retry {attempt} in {delay:?}");
        tokio::time::sleep(delay).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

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

    /// Answers each connection with the next response, then with the last one.
    /// Returns the address and the number of requests so far.
    async fn serve(responses: Vec<&'static str>) -> (url::Url, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/ws/2/x", listener.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let counter = count.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let index = counter.fetch_add(1, Ordering::SeqCst);
                let (head, body) = responses[index.min(responses.len() - 1)]
                    .split_once('|')
                    .unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                assert!(String::from_utf8(request).unwrap().contains("test-agent"));
                let response = format!(
                    "HTTP/1.1 {head}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url.parse().unwrap(), count)
    }

    async fn get(url: url::Url) -> Result<String> {
        let policy = RetryPolicy {
            max_retries: 3,
            backoff: Duration::from_millis(5),
            second: Duration::from_millis(40),
        };
        get_with(
            url,
            "test-agent",
            &RateLimiter::new(Duration::ZERO),
            &policy,
        )
        .await
    }

    #[tokio::test]
    async fn overloaded_servers_are_asked_again() {
        let (url, count) = serve(vec!["509 Busy|", "503 Busy|", "200 OK|fine"]).await;
        assert_eq!(get(url).await.unwrap(), "fine");
        assert_eq!(count.load(Ordering::SeqCst), 3);

        let (url, count) = serve(vec!["509 Busy|too much"]).await;
        let error = get(url).await.unwrap_err();
        assert!(
            matches!(error, MusicBrainzError::HttpStatus { status: 509, ref body } if body == "too much")
        );
        assert_eq!(count.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn the_server_can_say_when_to_try_again() {
        let (url, count) = serve(vec!["429 Slow\r\nretry-after: 3|", "200 OK|fine"]).await;
        let start = Instant::now();
        assert_eq!(get(url).await.unwrap(), "fine");
        assert!(start.elapsed() >= Duration::from_millis(120));
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn other_errors_are_final() {
        for (response, expected) in [
            ("404 Missing|", 404),
            ("400 Bad|", 400),
            ("500 Broken|", 500),
        ] {
            let (url, count) = serve(vec![response]).await;
            let error = get(url).await.unwrap_err();
            assert!(
                matches!(error, MusicBrainzError::HttpStatus { status, .. } if status == expected)
            );
            assert_eq!(count.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn waits_grow_but_stay_bounded() {
        let policy = RetryPolicy::default();
        let delay = |attempt, after| policy.delay(StatusCode::SERVICE_UNAVAILABLE, attempt, after);
        let millis = |ms| Some(Duration::from_millis(ms));
        assert_eq!(
            [delay(0, None), delay(1, None), delay(2, None)],
            [millis(1500), millis(3000), millis(6000)]
        );
        assert_eq!(delay(3, None), None);
        assert_eq!(delay(0, Some(5)), millis(5000));
        assert_eq!(delay(0, Some(u32::MAX)), Some(MAX_RETRY_AFTER));
    }
}
