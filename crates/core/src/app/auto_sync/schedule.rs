//! When to sync next. Knows nothing about networks, only about time.

use std::time::Duration;

use tokio::time::Instant;

use crate::config::NetworkConfig;

/// Lets the network find its way out before the first sync.
const START_DELAY: Duration = Duration::from_secs(2);
/// Until the next attempt while another sync is running.
const BUSY_DELAY: Duration = Duration::from_secs(5);
/// Queues are shared by devices that are used at the same time.
const QUEUE_DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoSyncSettings {
    on_start: bool,
    interval: Option<Duration>,
    debounce: Option<Duration>,
}

impl From<&NetworkConfig> for AutoSyncSettings {
    fn from(config: &NetworkConfig) -> Self {
        let duration = |secs: u64| (secs > 0).then(|| Duration::from_secs(secs));
        Self {
            on_start: config.auto_sync_on_start,
            interval: duration(config.auto_sync_interval_secs),
            debounce: duration(config.auto_sync_debounce_secs),
        }
    }
}

impl AutoSyncSettings {
    /// Who does not want syncs after changes does not want these either.
    fn queue_debounce(&self) -> Option<Duration> {
        self.debounce.map(|debounce| debounce.min(QUEUE_DEBOUNCE))
    }
}

#[derive(Debug)]
pub(super) struct Schedule {
    settings: AutoSyncSettings,
    /// The regular sync, or the one after the start.
    regular: Option<Instant>,
    /// Set while there are local changes to send.
    changes: Option<Instant>,
    /// The same for changes to queues, which cannot wait that long.
    queues: Option<Instant>,
}

impl Schedule {
    pub(super) fn new(settings: AutoSyncSettings, now: Instant) -> Self {
        let mut schedule = Self {
            settings,
            regular: None,
            changes: None,
            queues: None,
        };
        schedule.configure(settings, now);
        if settings.on_start {
            schedule.regular = Some(now + START_DELAY);
        }
        schedule
    }

    pub(super) fn configure(&mut self, settings: AutoSyncSettings, now: Instant) {
        self.settings = settings;
        self.regular = after(now, settings.interval);
        self.changes = self.changes.and(after(now, settings.debounce));
        self.queues = self
            .queues
            .and(settings.queue_debounce().map(|delay| now + delay));
    }

    /// Something changed on this device. Waits until nothing did for a while.
    pub(super) fn changed(&mut self, now: Instant) {
        self.changes = after(now, self.settings.debounce);
    }

    /// A queue changed on this device.
    pub(super) fn queue_changed(&mut self, now: Instant) {
        self.queues = self.settings.queue_debounce().map(|delay| now + delay);
    }

    pub(super) fn next(&self) -> Option<Instant> {
        [self.regular, self.changes, self.queues]
            .into_iter()
            .flatten()
            .min()
    }

    /// A sync with everybody makes all others that are due superfluous.
    pub(super) fn synced(&mut self, now: Instant) {
        self.regular = after(now, self.settings.interval);
        self.changes = None;
        self.queues = None;
    }

    /// Another sync was running, which may have missed the latest changes.
    pub(super) fn busy(&mut self, now: Instant) {
        self.regular = after(now, self.settings.interval);
        self.changes = self.changes.map(|_| now + BUSY_DELAY);
        self.queues = self.queues.map(|_| now + QUEUE_DEBOUNCE);
    }
}

/// `None` if switched off, or too far in the future to ever happen.
fn after(now: Instant, delay: Option<Duration>) -> Option<Instant> {
    delay.and_then(|delay| now.checked_add(delay))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn settings(on_start: bool, interval: u64, debounce: u64) -> AutoSyncSettings {
        AutoSyncSettings::from(&NetworkConfig {
            auto_sync_on_start: on_start,
            auto_sync_interval_secs: interval,
            auto_sync_debounce_secs: debounce,
            ..Default::default()
        })
    }

    #[test]
    fn syncs_after_the_start_and_then_regularly() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(true, 900, 10), now);
        assert_eq!(schedule.next(), Some(now + START_DELAY));
        schedule.synced(now);
        assert_eq!(schedule.next(), Some(now + secs(900)));
        let schedule = Schedule::new(settings(false, 900, 10), now);
        assert_eq!(schedule.next(), Some(now + secs(900)));
    }

    #[test]
    fn a_burst_of_changes_leads_to_one_sync() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(false, 900, 10), now);
        for second in 0..60 {
            schedule.changed(now + secs(second));
        }
        assert_eq!(schedule.next(), Some(now + secs(69)));
        schedule.synced(now + secs(70));
        assert_eq!(schedule.next(), Some(now + secs(970)));
    }

    #[test]
    fn queues_do_not_wait_for_other_changes() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(false, 900, 10), now);
        schedule.queue_changed(now);
        schedule.changed(now);
        assert_eq!(schedule.next(), Some(now + QUEUE_DEBOUNCE));
        schedule.busy(now + secs(1));
        assert_eq!(schedule.next(), Some(now + secs(1) + QUEUE_DEBOUNCE));
        schedule.synced(now + secs(2));
        assert_eq!(schedule.next(), Some(now + secs(902)));
        let mut schedule = Schedule::new(settings(false, 0, 0), now);
        schedule.queue_changed(now);
        assert_eq!(schedule.next(), None, "syncs after changes are off");
    }

    #[test]
    fn zero_switches_syncs_off() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(false, 0, 0), now);
        schedule.changed(now);
        assert_eq!(schedule.next(), None);
        schedule.configure(settings(true, u64::MAX, 0), now);
        assert_eq!(schedule.next(), None, "never reached");
    }

    #[test]
    fn new_settings_apply_to_waiting_changes() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(false, 0, 10), now);
        schedule.changed(now);
        schedule.configure(settings(false, 0, 30), now);
        assert_eq!(schedule.next(), Some(now + secs(30)));
        schedule.configure(settings(false, 0, 0), now);
        assert_eq!(schedule.next(), None);
    }

    #[test]
    fn changes_are_not_forgotten_while_another_sync_runs() {
        let now = Instant::now();
        let mut schedule = Schedule::new(settings(false, 900, 10), now);
        schedule.busy(now);
        assert_eq!(schedule.next(), Some(now + secs(900)));
        schedule.changed(now);
        schedule.busy(now);
        assert_eq!(schedule.next(), Some(now + BUSY_DELAY));
    }
}
