use super::*;

#[test]
fn the_soft_knee_leaves_quiet_levels_and_compresses_loud_ones() {
    assert_eq!(soft_knee(-40.0, -20.0, 4.0, 6.0), -40.0);
    assert!((soft_knee(0.0, -20.0, 4.0, 6.0) + 15.0).abs() < 1e-9);
    let below = soft_knee(-21.0, -20.0, 4.0, 6.0);
    assert!(below < -21.0 && below > -22.0);
}

#[test]
fn a_burst_rises_and_falls_back() {
    let points = burst(Timing {
        attack_ms: 5.0,
        hold_ms: 0.0,
        release_ms: 50.0,
    });
    assert_eq!(points.first().map(|p| p[1]), Some(0.0));
    assert!(points.iter().any(|p| p[1] > 0.99));
    assert!(points.last().map_or(1.0, |p| p[1]) < 0.05);
}

#[test]
fn filter_responses_pass_and_stop_where_expected() {
    assert!(svf_db(SvfKind::LowPass, 1000.0, 1.4, 50.0).abs() < 0.1);
    assert!(svf_db(SvfKind::LowPass, 1000.0, 1.4, 10_000.0) < -30.0);
    assert!(svf_db(SvfKind::HighPass, 1000.0, 1.4, 50.0) < -40.0);
    assert!(svf_db(SvfKind::Notch, 1000.0, 1.4, 1000.0) < -60.0);
}

#[test]
fn a_band_split_steps_between_band_gains() {
    let points = band_split(&[2_000.0, 200.0], &[0.0, 6.0, -6.0]);
    assert_eq!(points.first(), Some(&[0.0, 0.5]));
    assert_eq!(points.last(), Some(&[1.0, 0.25]));
    assert_eq!(points.len(), 2 + 3 * 2);
    assert!(points.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
}
