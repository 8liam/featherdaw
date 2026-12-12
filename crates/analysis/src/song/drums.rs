//! Drum hits on the sixteenth grid, the averaged one-bar pattern and swing.

use super::config::{
    DRUM_BAR_MIN_ACTIVITY, DRUM_FULL_HITS, DRUM_HIT_FRACTION, PEAK_QUANTILE, STEP_WINDOW_AFTER,
    STEP_WINDOW_BEFORE, SWING_FULL_DELAY_STEPS,
};
use super::frames::ShortFrames;
use super::grid::Bar;
use super::stats::{cosine, mean, parabolic_offset, quantile, unit, window_peak};
use super::types::{DrumGrid, STEPS_PER_BAR};
use crate::config::EPSILON;

/// One drum band's hits per bar: strength 0 to 1 per step (0 when no hit),
/// and the time each hit peaked.
#[derive(Debug, Clone, Default)]
struct BandHits {
    strength: Vec<[f32; STEPS_PER_BAR]>,
    peak_secs: Vec<[f64; STEPS_PER_BAR]>,
}

/// Per-bar activity of the three drum bands, 0 to 1.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct DrumActivity {
    pub kick: f32,
    pub snare: f32,
    pub hats: f32,
}

/// Drum pattern and per-bar activity.
#[derive(Debug, Clone)]
pub(super) struct DrumAnalysis {
    pub grid: DrumGrid,
    pub activity: Vec<DrumActivity>,
}

/// Samples band flux at every sixteenth and averages the bars where drums play.
///
/// Each step takes the largest flux from `STEP_WINDOW_BEFORE` before to
/// `STEP_WINDOW_AFTER` after it (in steps), so late swung hits still count.
/// A hit is a step over `DRUM_HIT_FRACTION` of the band's
/// `PEAK_QUANTILE` level; its strength is its level over that reference,
/// capped at 1. Kick reads flux under 150 Hz, snare the noise-weighted mid
/// flux, hats flux over 5 kHz. Bars whose summed activity reaches
/// `DRUM_BAR_MIN_ACTIVITY` are drum bars.
///
/// Swing is the mean delay of off-beat sixteenth hats behind their grid
/// slot, less the mean delay of on-beat ones (the detector's own lag), over
/// `SWING_FULL_DELAY_STEPS`.
pub(super) fn analyze_drums(short: &ShortFrames, bars: &[Bar]) -> DrumAnalysis {
    let kick = band_hits(&short.low, short.hop_secs, bars);
    let snare = band_hits(&short.noisy, short.hop_secs, bars);
    let hats = band_hits(&short.high, short.hop_secs, bars);
    let activity: Vec<DrumActivity> = (0..bars.len())
        .map(|bar| DrumActivity {
            kick: bar_activity(&kick, bar),
            snare: bar_activity(&snare, bar),
            hats: bar_activity(&hats, bar),
        })
        .collect();
    let drum_bars: Vec<usize> = activity
        .iter()
        .enumerate()
        .filter(|(_, a)| a.kick + a.snare + a.hats >= DRUM_BAR_MIN_ACTIVITY)
        .map(|(bar, _)| bar)
        .collect();
    let average = |hits: &BandHits| -> Vec<f32> {
        (0..STEPS_PER_BAR)
            .map(|step| {
                let values: Vec<f32> = drum_bars
                    .iter()
                    .filter_map(|bar| hits.strength.get(*bar).and_then(|s| s.get(step)).copied())
                    .collect();
                unit(mean(&values))
            })
            .collect()
    };
    let (kick_grid, snare_grid, hats_grid) = (average(&kick), average(&snare), average(&hats));
    let pattern: Vec<f32> = [kick_grid.as_slice(), &snare_grid, &hats_grid].concat();
    let consistency: Vec<f32> = drum_bars
        .iter()
        .map(|bar| {
            let row: Vec<f32> = [&kick, &snare, &hats]
                .iter()
                .flat_map(|hits| {
                    hits.strength
                        .get(*bar)
                        .copied()
                        .unwrap_or([0.0; STEPS_PER_BAR])
                })
                .collect();
            cosine(&row, &pattern)
        })
        .collect();
    DrumAnalysis {
        grid: DrumGrid {
            kick: kick_grid,
            snare: snare_grid,
            hats: hats_grid,
            swing: swing(&hats, bars, &drum_bars),
            bars_used: drum_bars.len() as u32,
            confidence: unit(mean(&consistency)),
        },
        activity,
    }
}

fn band_hits(flux: &[f32], hop_secs: f32, bars: &[Bar]) -> BandHits {
    let mut raw: Vec<[(f32, f64); STEPS_PER_BAR]> = Vec::with_capacity(bars.len());
    for bar in bars {
        raw.push(std::array::from_fn(|step| {
            let time = bar.steps.get(step).copied().unwrap_or(bar.start);
            let from = time - STEP_WINDOW_BEFORE * bar.step_secs;
            let to = time + STEP_WINDOW_AFTER * bar.step_secs;
            window_peak(flux, hop_secs, from, to).map_or((0.0, time), |(frame, value)| {
                let offset = f64::from(parabolic_offset(flux, frame));
                (value, (frame as f64 + offset) * f64::from(hop_secs))
            })
        }));
    }
    let levels: Vec<f32> = raw.iter().flat_map(|bar| bar.map(|(v, _)| v)).collect();
    let reference = quantile(&levels, PEAK_QUANTILE);
    BandHits {
        strength: raw
            .iter()
            .map(|bar| {
                bar.map(|(value, _)| {
                    if reference > EPSILON && value >= DRUM_HIT_FRACTION * reference {
                        (value / reference).min(1.0)
                    } else {
                        0.0
                    }
                })
            })
            .collect(),
        peak_secs: raw.iter().map(|bar| bar.map(|(_, t)| t)).collect(),
    }
}

fn bar_activity(hits: &BandHits, bar: usize) -> f32 {
    hits.strength.get(bar).map_or(0.0, |steps| {
        unit(steps.iter().sum::<f32>() / DRUM_FULL_HITS)
    })
}

fn swing(hats: &BandHits, bars: &[Bar], drum_bars: &[usize]) -> f32 {
    let (mut on, mut on_weight, mut off, mut off_weight) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for bar_index in drum_bars {
        let (Some(bar), Some(strength), Some(peaks)) = (
            bars.get(*bar_index),
            hats.strength.get(*bar_index),
            hats.peak_secs.get(*bar_index),
        ) else {
            continue;
        };
        if bar.step_secs <= 0.0 {
            continue;
        }
        for step in 0..STEPS_PER_BAR {
            let weight = f64::from(strength.get(step).copied().unwrap_or(0.0));
            if weight <= 0.0 {
                continue;
            }
            let nominal = bar.steps.get(step).copied().unwrap_or(bar.start);
            let delay = (peaks.get(step).copied().unwrap_or(nominal) - nominal) / bar.step_secs;
            if step % 2 == 1 {
                off += weight * delay;
                off_weight += weight;
            } else {
                on += weight * delay;
                on_weight += weight;
            }
        }
    }
    if off_weight <= 0.0 {
        return 0.0;
    }
    let lag = if on_weight > 0.0 { on / on_weight } else { 0.0 };
    unit(((off / off_weight - lag) / SWING_FULL_DELAY_STEPS) as f32)
}
