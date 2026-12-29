//! Hybrid Logical Clock: wall-clock time plus a counter and node tiebreaker.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{NodeId, SyncError};

const MS_PER_DAY: u64 = 86_400_000;
/// 9999-12-31T23:59:59.999Z, the last instant with a fixed-width encoding.
const MAX_TS_MS: u64 = 253_402_300_799_999;

/// Causal timestamp. Field order defines the ordering, which always matches the
/// ordering of the fixed-width string form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hlc {
    pub ts_ms: u64,
    pub counter: u16,
    pub node_id: NodeId,
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(self.ts_ms / MS_PER_DAY);
        let ms = self.ts_ms % MS_PER_DAY;
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z-{:04x}-{}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1_000 % 60,
            ms % 1_000,
            self.counter,
            self.node_id
        )
    }
}

impl FromStr for Hlc {
    type Err = SyncError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let invalid = || SyncError::InvalidHlc(s.to_string());
        if s.len() != 46 || !s.is_ascii() {
            return Err(invalid());
        }
        let number = |start: usize, end: usize| s[start..end].parse::<u64>().map_err(|_| invalid());
        let days =
            days_from_civil(number(0, 4)?, number(5, 7)?, number(8, 10)?).ok_or_else(invalid)?;
        let ts_ms = days * MS_PER_DAY
            + number(11, 13)? * 3_600_000
            + number(14, 16)? * 60_000
            + number(17, 19)? * 1_000
            + number(20, 23)?;
        let hlc = Self {
            ts_ms,
            counter: u16::from_str_radix(&s[25..29], 16).map_err(|_| invalid())?,
            node_id: s[30..].parse().map_err(|_| invalid())?,
        };
        // Only the canonical spelling is accepted: this also validates
        // separators, digit case and out-of-range components.
        if hlc.ts_ms > MAX_TS_MS || hlc.to_string() != s {
            return Err(invalid());
        }
        Ok(hlc)
    }
}

super::serde_as_string!(Hlc);

/// Days since 1970-01-01 to `(year, month, day)` (proleptic Gregorian).
pub(crate) fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + u64::from(month <= 2), month, day)
}

fn days_from_civil(year: u64, month: u64, day: u64) -> Option<u64> {
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let yoe = y % 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(y / 400 * 146_097 + doe - 719_468)
}

/// Source of wall-clock time, injectable for deterministic tests.
pub trait TimeSource: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// The operating system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTimeSource;

impl TimeSource for SystemTimeSource {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
            .unwrap_or(0)
    }
}

impl<T: TimeSource + ?Sized> TimeSource for Arc<T> {
    fn now_ms(&self) -> u64 {
        (**self).now_ms()
    }
}

/// Furthest a remote clock may be ahead of ours (5 minutes).
pub const DEFAULT_MAX_DRIFT_MS: u64 = 5 * 60 * 1000;

/// Issues strictly increasing [`Hlc`]s for one device.
#[derive(Debug, Clone)]
pub struct HlcClock<T: TimeSource = SystemTimeSource> {
    node_id: NodeId,
    last: Hlc,
    max_drift_ms: u64,
    time: T,
}

impl<T: TimeSource> HlcClock<T> {
    pub fn new(node_id: NodeId, time: T) -> Self {
        Self {
            node_id,
            last: Hlc {
                ts_ms: 0,
                counter: 0,
                node_id,
            },
            max_drift_ms: DEFAULT_MAX_DRIFT_MS,
            time,
        }
    }

    pub fn with_max_drift_ms(mut self, max_drift_ms: u64) -> Self {
        self.max_drift_ms = max_drift_ms;
        self
    }

    /// Resume from a persisted timestamp so issued values never go backwards.
    pub fn restore(&mut self, last: Hlc) {
        self.last = self.last.max(last);
    }

    pub const fn node_id(&self) -> NodeId {
        self.node_id
    }

    /// Most recent timestamp issued or observed.
    pub const fn last(&self) -> Hlc {
        self.last
    }

    pub fn now_ms(&self) -> u64 {
        self.time.now_ms()
    }

    /// Issue a timestamp for a local change.
    pub fn tick(&mut self) -> Result<Hlc, SyncError> {
        self.advance(self.last)
    }

    /// Reject a remote timestamp that is too far in the future.
    pub fn check_drift(&self, remote: &Hlc) -> Result<(), SyncError> {
        let wall = self.time.now_ms();
        if remote.ts_ms > wall.saturating_add(self.max_drift_ms) {
            return Err(SyncError::ClockDriftExceeded {
                ahead_ms: remote.ts_ms - wall,
                max_drift_ms: self.max_drift_ms,
            });
        }
        Ok(())
    }

    /// Observe a remote timestamp; later ticks sort after it.
    pub fn receive(&mut self, remote: &Hlc) -> Result<Hlc, SyncError> {
        self.check_drift(remote)?;
        self.advance(self.last.max(*remote))
    }

    fn advance(&mut self, floor: Hlc) -> Result<Hlc, SyncError> {
        let wall = self.time.now_ms();
        let (ts_ms, counter) = if wall > floor.ts_ms {
            (wall, 0)
        } else {
            let next = floor.counter.checked_add(1);
            (floor.ts_ms, next.ok_or(SyncError::ClockCounterOverflow)?)
        };
        if ts_ms > MAX_TS_MS {
            return Err(SyncError::InvalidHlc(format!(
                "timestamp {ts_ms} out of range"
            )));
        }
        self.last = Hlc {
            ts_ms,
            counter,
            node_id: self.node_id,
        };
        Ok(self.last)
    }
}

#[cfg(test)]
#[path = "hlc_tests.rs"]
mod tests;
