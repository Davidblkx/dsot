use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

#[derive(Default)]
struct FakeTime(AtomicU64);

impl TimeSource for FakeTime {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

const NOW: u64 = 1_800_000_000_000;

fn clock() -> (Arc<FakeTime>, HlcClock<Arc<FakeTime>>) {
    let time = Arc::new(FakeTime(AtomicU64::new(NOW)));
    (time.clone(), HlcClock::new(NodeId::new([7; 8]), time))
}

fn hlc(ts_ms: u64, counter: u16, node: u8) -> Hlc {
    Hlc {
        ts_ms,
        counter,
        node_id: NodeId::new([node; 8]),
    }
}

#[test]
fn formats_known_instants() {
    let node_id: NodeId = "0123456789abcdef".parse().unwrap();
    let value = Hlc {
        ts_ms: 1_798_551_248_123,
        counter: 0,
        node_id,
    };
    assert_eq!(
        value.to_string(),
        "2026-12-29T13:34:08.123Z-0000-0123456789abcdef"
    );
    assert!(
        hlc(951_782_400_000, 0, 0)
            .to_string()
            .starts_with("2000-02-29T00:00:00.000Z")
    );
    assert!(
        hlc(0, 0, 0)
            .to_string()
            .starts_with("1970-01-01T00:00:00.000Z")
    );
    assert!(
        hlc(MAX_TS_MS, 0, 0)
            .to_string()
            .starts_with("9999-12-31T23:59:59.999Z")
    );
}

#[test]
fn string_order_matches_struct_order_and_round_trips() {
    let mut values = Vec::new();
    for ts in [
        0,
        1,
        999,
        1_000,
        59_999,
        951_782_399_999,
        951_782_400_000,
        NOW,
        NOW + 1,
        MAX_TS_MS,
    ] {
        for counter in [0, 9, 10, 255, 4096, u16::MAX] {
            for node in [0, 9, 0x10, 0xff] {
                values.push(hlc(ts, counter, node));
            }
        }
    }
    for a in &values {
        assert_eq!(a.to_string().parse::<Hlc>().unwrap(), *a);
        for b in &values {
            assert_eq!(a.cmp(b), a.to_string().cmp(&b.to_string()));
        }
    }
}

#[test]
fn every_day_round_trips() {
    for day in (0..=MAX_TS_MS / MS_PER_DAY).step_by(13) {
        let (y, m, d) = civil_from_days(day);
        assert_eq!(days_from_civil(y, m, d), Some(day));
    }
}

#[test]
fn rejects_non_canonical_strings() {
    for bad in [
        "",
        "2026-02-30T13:34:08.123Z-0000-0123456789abcdef",
        "2026-12-29T24:34:08.123Z-0000-0123456789abcdef",
        "2026-12-29 13:34:08.123Z-0000-0123456789abcdef",
        "2026-12-29T13:34:08.123Z-00FF-0123456789abcdef",
        "2026-12-29T13:34:08.123Z-0000-0123456789abcde",
        "2026-13-29T13:34:08.123Z-0000-0123456789abcdef",
        "+026-12-29T13:34:08.123Z-0000-0123456789abcdef",
    ] {
        assert!(bad.parse::<Hlc>().is_err(), "{bad}");
    }
}

#[test]
fn tick_is_monotonic_when_time_freezes_or_rewinds() {
    let (time, mut clock) = clock();
    let mut previous = clock.tick().unwrap();
    for step in 0..100_u64 {
        if step == 50 {
            time.0.store(NOW - 60_000, Ordering::SeqCst);
        }
        let next = clock.tick().unwrap();
        assert!(next > previous);
        previous = next;
    }
    time.0.store(NOW + 1, Ordering::SeqCst);
    assert_eq!(clock.tick().unwrap(), hlc(NOW + 1, 0, 7));
}

#[test]
fn tick_reports_counter_overflow() {
    let (_, mut clock) = clock();
    clock.restore(hlc(NOW, u16::MAX, 7));
    assert_eq!(clock.tick(), Err(SyncError::ClockCounterOverflow));
}

#[test]
fn receive_advances_past_remote_within_drift_only() {
    let (_, mut clock) = clock();
    let local = clock.tick().unwrap();
    let remote = hlc(NOW + 10_000, 3, 0xff);
    clock.receive(&remote).unwrap();
    let next = clock.tick().unwrap();
    assert!(next > remote && next > local);

    let before = clock.last();
    let poisoned = hlc(NOW + 600_000, 0, 1);
    assert!(matches!(
        clock.receive(&poisoned),
        Err(SyncError::ClockDriftExceeded {
            ahead_ms: 600_000,
            ..
        })
    ));
    assert_eq!(clock.last(), before);
}

#[test]
fn receive_of_an_old_remote_keeps_moving_forward() {
    let (_, mut clock) = clock();
    let local = clock.tick().unwrap();
    assert!(clock.receive(&hlc(5, 9, 1)).unwrap() > local);
}
