//! Keeps transfers in the background from using the whole connection.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::{Instant, sleep_until};

/// How much of the allowance can be saved up while nothing is transferred.
/// Makes up for timers that are not exact.
const BURST: Duration = Duration::from_millis(100);

/// A token bucket shared by all of its clones, so that a limit holds for
/// parallel transfers together.
#[derive(Debug, Clone, Default)]
pub struct BandwidthLimiter {
    /// 0 for no limit.
    bytes_per_sec: u64,
    /// When everything let through so far is paid for.
    paid_at: Arc<Mutex<Option<Instant>>>,
}

impl BandwidthLimiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        Self {
            bytes_per_sec,
            paid_at: Arc::default(),
        }
    }

    /// Wait until this many bytes may be transferred.
    pub async fn acquire(&self, bytes: u64) {
        if self.bytes_per_sec == 0 {
            return;
        }
        let until = self.reserve(bytes, Instant::now());
        sleep_until(until).await;
    }

    /// Time that this many bytes take, without any other transfers.
    pub(super) fn time_for(&self, bytes: u64) -> Duration {
        if self.bytes_per_sec == 0 {
            return Duration::ZERO;
        }
        let nanos = u128::from(bytes) * 1_000_000_000 / u128::from(self.bytes_per_sec);
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }

    fn reserve(&self, bytes: u64, now: Instant) -> Instant {
        let mut paid_at = self.paid_at.lock().unwrap_or_else(PoisonError::into_inner);
        let earliest = now.checked_sub(BURST).unwrap_or(now);
        let start = paid_at.map_or(now, |paid_at| paid_at.max(earliest));
        // Waits before more is transferred, so a big chunk never gets stuck.
        let end = start.checked_add(self.time_for(bytes));
        *paid_at = Some(end.unwrap_or(start));
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn time_of(transfers: impl Future<Output = ()>) -> Duration {
        let start = Instant::now();
        transfers.await;
        start.elapsed()
    }

    fn assert_close(actual: Duration, expected: Duration) {
        let difference = actual.abs_diff(expected);
        assert!(difference <= BURST * 2, "{actual:?} is not {expected:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn no_limit_means_no_waiting() {
        let limiter = BandwidthLimiter::new(0);
        let time = time_of(async {
            for _ in 0..1000 {
                limiter.acquire(u64::MAX).await;
            }
        });
        assert_eq!(time.await, Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_burst_is_spread_over_time() {
        let limiter = BandwidthLimiter::new(1000);
        let time = time_of(async {
            for _ in 0..100 {
                limiter.acquire(100).await;
            }
        });
        assert_close(time.await, Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn parallel_transfers_share_the_limit() {
        let limiter = BandwidthLimiter::new(1000);
        let transfer = || {
            let limiter = limiter.clone();
            async move {
                for _ in 0..50 {
                    limiter.acquire(100).await;
                }
            }
        };
        let both = async {
            tokio::join!(transfer(), transfer());
        };
        assert_close(time_of(both).await, Duration::from_secs(10));
    }

    #[tokio::test(start_paused = true)]
    async fn a_long_pause_does_not_save_up_a_flood() {
        let limiter = BandwidthLimiter::new(1000);
        limiter.acquire(100).await;
        tokio::time::sleep(Duration::from_secs(3600)).await;
        let time = time_of(async {
            for _ in 0..20 {
                limiter.acquire(100).await;
            }
        });
        assert_close(time.await, Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn absurd_sizes_do_not_overflow() {
        let limiter = BandwidthLimiter::new(1);
        limiter.acquire(u64::MAX).await;
        assert_eq!(limiter.time_for(u64::MAX), Duration::from_nanos(u64::MAX));
    }
}
