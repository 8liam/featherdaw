use super::*;

const FOUR_FOUR: TimeSignature = TimeSignature {
    numerator: 4,
    denominator: 4,
};

#[test]
fn grid_lengths() {
    assert_eq!(ticks_per_step(), Tick(24));
    assert_eq!(ticks_per_beat(), Tick(96));
    assert_eq!(ticks_per_bar(FOUR_FOUR), Tick(384));
    let six_eight = TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!(ticks_per_bar(six_eight), Tick(288));
}

#[test]
fn conversions_round_trip() {
    assert_eq!(tick_to_step(step_to_tick(17)), 17);
    assert_eq!(tick_to_beat(beat_to_tick(9)), 9);
    assert_eq!(tick_to_bar(bar_to_tick(3, FOUR_FOUR), FOUR_FOUR), 3);
}

#[test]
fn snap_rounding_modes() {
    let snap = |tick, round| snap_tick(Tick(tick), Snap::Step, FOUR_FOUR, round).0;
    assert_eq!(snap(25, SnapRound::Floor), 24);
    assert_eq!(snap(35, SnapRound::Nearest), 24);
    assert_eq!(snap(36, SnapRound::Nearest), 48);
    assert_eq!(snap(25, SnapRound::Ceil), 48);
    assert_eq!(snap(48, SnapRound::Ceil), 48);
}

#[test]
fn snap_grids() {
    let floor = |snap| snap_tick(Tick(500), snap, FOUR_FOUR, SnapRound::Floor).0;
    assert_eq!(floor(Snap::None), 500);
    assert_eq!(floor(Snap::Line), 480);
    assert_eq!(floor(Snap::QuarterStep), 498);
    assert_eq!(floor(Snap::HalfStep), 492);
    assert_eq!(floor(Snap::Step), 480);
    assert_eq!(floor(Snap::Beat), 480);
    assert_eq!(floor(Snap::Bar), 384);
}

#[test]
fn frames_per_tick_at_120_bpm() {
    assert!((frames_per_tick(48_000, Bpm(120.0)) - 250.0).abs() < 1e-9);
    assert!(frames_per_tick(48_000, Bpm(0.0)).is_finite());
}
