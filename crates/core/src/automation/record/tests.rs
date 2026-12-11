use super::*;
use crate::config::{RECORDED_AUTOMATION_MIN_SPACING, RECORDED_AUTOMATION_TOLERANCE};

fn rec(time: u64, value: f32) -> RecordedPoint {
    RecordedPoint {
        time: Tick(time),
        value,
    }
}

fn times(points: &[AutomationPoint]) -> Vec<u64> {
    points.iter().map(|point| point.time.0).collect()
}

#[test]
fn thinning_drops_points_on_a_straight_line() {
    let ramp: Vec<_> = (0..=100).map(|t| rec(t * 4, t as f32 / 100.0)).collect();
    let thinned = thin_points(&ramp, RECORDED_AUTOMATION_TOLERANCE, Tick(1));
    assert_eq!(thinned, vec![rec(0, 0.0), rec(400, 1.0)]);
}

#[test]
fn thinning_keeps_corners() {
    let mut points: Vec<_> = (0..=10).map(|t| rec(t * 10, t as f32 / 10.0)).collect();
    points.extend((1..=10).map(|t| rec(100 + t * 10, 1.0 - t as f32 / 10.0)));
    let thinned = thin_points(&points, RECORDED_AUTOMATION_TOLERANCE, Tick(1));
    assert_eq!(thinned, vec![rec(0, 0.0), rec(100, 1.0), rec(200, 0.0)]);
}

#[test]
fn thinning_merges_same_tick_and_close_points() {
    let points = [rec(0, 0.1), rec(0, 0.2), rec(1, 0.9), rec(10, 0.3)];
    let thinned = thin_points(&points, 0.0, RECORDED_AUTOMATION_MIN_SPACING);
    assert_eq!(thinned, vec![rec(0, 0.2), rec(10, 0.3)]);
}

#[test]
fn thinning_always_keeps_the_last_point() {
    let points = [rec(0, 0.0), rec(1, 0.5)];
    let thinned = thin_points(&points, 0.0, Tick(10));
    assert_eq!(thinned, vec![rec(0, 0.0), rec(1, 0.5)]);
}

#[test]
fn passes_split_where_time_goes_back() {
    let points = [rec(0, 0.0), rec(50, 0.5), rec(10, 0.1), rec(20, 0.2)];
    let passes = split_passes(&points);
    assert_eq!(passes.len(), 2);
    assert_eq!(passes[1], &[rec(10, 0.1), rec(20, 0.2)]);
    assert!(split_passes(&[]).is_empty());
}

#[test]
fn overwrite_replaces_only_the_recorded_range() {
    let existing = [
        flat(Tick(0), 0.0),
        flat(Tick(100), 1.0),
        flat(Tick(400), 0.0),
    ];
    let recorded = [rec(150, 0.2), rec(250, 0.3)];
    let points = overwrite_points(&existing, &recorded);
    assert_eq!(times(&points), vec![0, 100, 149, 150, 250, 251, 400]);
    // The anchors hold the old curve just outside the range.
    assert!((points[2].value - value_at(&existing, 149.0).unwrap()).abs() < 1e-6);
    assert!((points[5].value - value_at(&existing, 251.0).unwrap()).abs() < 1e-6);
    // Outside the range the old curve is unchanged.
    assert_eq!(value_at(&points, 50.0), value_at(&existing, 50.0));
    assert_eq!(value_at(&points, 300.0), value_at(&existing, 300.0));
    assert_eq!(value_at(&points, 200.0), Some(0.25));
}

#[test]
fn overwrite_without_old_points_outside_adds_no_anchor() {
    let existing = [flat(Tick(100), 0.5), flat(Tick(200), 0.6)];
    let points = overwrite_points(&existing, &[rec(50, 0.1), rec(300, 0.9)]);
    assert_eq!(times(&points), vec![50, 300]);
    assert_eq!(overwrite_points(&existing, &[]), existing.to_vec());
    assert_eq!(times(&overwrite_points(&[], &[rec(5, 0.1)])), vec![5]);
}
