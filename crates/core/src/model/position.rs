/// Distance between items that are next to each other, unless something was
/// put in between.
const STEP: f64 = 1000.0;
/// Closer items could not be told apart reliably.
const MIN_GAP: f64 = 1e-9;

/// A place between two items, or at the start or end of a list. `None` if
/// there is no room left; then all items need [`spaced_positions`].
pub fn position_between(before: Option<f64>, after: Option<f64>) -> Option<f64> {
    positions_between(before, after, 1)?.pop()
}

/// Like [`position_between`] for several items in a row.
pub fn positions_between(
    before: Option<f64>,
    after: Option<f64>,
    count: usize,
) -> Option<Vec<f64>> {
    let steps = || (1..=u32::try_from(count).unwrap_or(u32::MAX)).map(f64::from);
    let (start, step) = match (before, after) {
        (Some(before), Some(after)) => {
            let step = (after - before) / (steps().next_back().unwrap_or(0.0) + 1.0);
            (before, step)
        }
        (before, None) => (before.unwrap_or(0.0), STEP),
        (None, Some(after)) => (after - STEP * (steps().next_back()? + 1.0), STEP),
    };
    let found: Vec<f64> = steps().map(|n| n.mul_add(step, start)).collect();
    // Far from zero, even larger gaps are lost to rounding.
    let ends = [before, after];
    let all = ends[0].iter().chain(&found).chain(ends[1].iter());
    let all: Vec<f64> = all.copied().collect();
    let has_room = step >= MIN_GAP && all.windows(2).all(|pair| pair[0] < pair[1]);
    has_room.then_some(found)
}

/// Places for all items of a list.
pub fn spaced_positions(count: usize) -> Vec<f64> {
    positions_between(None, None, count).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_place_everywhere() {
        assert_eq!(position_between(None, None), Some(1000.0));
        assert_eq!(position_between(Some(1000.0), None), Some(2000.0));
        assert_eq!(position_between(None, Some(1000.0)), Some(0.0));
        assert_eq!(position_between(Some(1.0), Some(2.0)), Some(1.5));
        let between = positions_between(Some(0.0), Some(4.0), 3);
        assert_eq!(between, Some(vec![1.0, 2.0, 3.0]));
        let first = positions_between(None, Some(0.0), 2);
        assert_eq!(first, Some(vec![-2000.0, -1000.0]));
        assert_eq!(spaced_positions(3), [1000.0, 2000.0, 3000.0]);
        assert!(spaced_positions(0).is_empty());
    }

    #[test]
    fn a_gap_is_used_up_at_some_point() {
        let (before, mut after, mut inserted) = (1000.0, 2000.0, 0);
        while let Some(between) = position_between(Some(before), Some(after)) {
            assert!(before < between && between < after);
            after = between;
            inserted += 1;
        }
        assert!((30..60).contains(&inserted), "{inserted}");
        assert_eq!(position_between(Some(1.0), Some(1.0)), None);
        assert_eq!(position_between(Some(1e300), None), None);
    }
}
