use super::*;
use crate::genre::Genre;

#[test]
fn metric_levels_rank_the_bar() {
    let levels: Vec<MetricLevel> = (0..8).map(MetricLevel::of_step).collect();
    assert_eq!(
        levels,
        [
            MetricLevel::Downbeat,
            MetricLevel::Sixteenth,
            MetricLevel::Offbeat,
            MetricLevel::Sixteenth,
            MetricLevel::Backbeat,
            MetricLevel::Sixteenth,
            MetricLevel::Offbeat,
            MetricLevel::Sixteenth,
        ]
    );
    assert_eq!(MetricLevel::of_step(8), MetricLevel::Beat);
    assert_eq!(MetricLevel::of_step(16), MetricLevel::Downbeat);
}

#[test]
fn every_genre_accents_strong_steps() {
    for genre in Genre::ALL {
        let dynamics = genre_feel(genre).dynamics;
        let at = |step| dynamics.velocity(1.0, step);
        assert!(at(0) > at(4), "{genre:?}");
        assert!(at(4) > at(2), "{genre:?}");
        assert!(at(2) > at(1), "{genre:?}");
        assert!(at(0) <= 1.0 && at(1) >= dynamics.floor);
    }
}

#[test]
fn default_humanize_is_subtle_and_overridable() {
    let off = crate::groove::Humanize::OFF;
    assert_eq!(default_humanize(Some(off), Some(Genre::Lofi), 9), off);
    let lofi = default_humanize(None, Some(Genre::Lofi), 9);
    assert_eq!(lofi.seed, 9);
    assert!(lofi.timing_ticks > 0 && lofi.velocity > 0.0 && lofi.velocity < 0.1);
    let neutral = default_humanize(None, None, 3);
    assert_eq!(neutral.timing_ticks, SUBTLE_TIMING_TICKS);
}
