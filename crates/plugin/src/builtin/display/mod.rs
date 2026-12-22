//! Helpers the built-in effects' editor pictures share: reading values,
//! a soft-knee level curve, a gain envelope over a tone burst, and simple
//! filter responses.

pub(in crate::builtin) mod config;

use config::*;

use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{CurvePoints, ValueOf, response_curve, response_x, tap_points};
use crate::param::ParamId;

/// The value of parameter `id`.
pub(in crate::builtin) fn read(value: ValueOf<'_>, id: u32) -> f64 {
    value(ParamId(id))
}

/// Decibels of a linear gain, floored.
pub(in crate::builtin) fn to_db(gain: f64) -> f64 {
    DB_PER_DECADE * gain.max(FLOOR_GAIN).log10()
}

/// Output level of a soft-knee compressor for `level`, all in dB. A ratio
/// below 1 expands.
pub(in crate::builtin) fn soft_knee(level: f64, threshold: f64, ratio: f64, knee: f64) -> f64 {
    let over = level - threshold;
    let slope = 1.0 / ratio.max(f64::EPSILON) - 1.0;
    if 2.0 * over < -knee {
        level
    } else if knee > 0.0 && 2.0 * over.abs() <= knee {
        let edge = over + knee / 2.0;
        level + slope * edge * edge / (2.0 * knee)
    } else {
        level + slope * over
    }
}

/// Timing of a detector: attack, hold and release in milliseconds.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct Timing {
    pub(in crate::builtin) attack_ms: f64,
    pub(in crate::builtin) hold_ms: f64,
    pub(in crate::builtin) release_ms: f64,
}

/// How a detector with `timing` follows a tone that starts and stops: 0 at
/// rest, 1 fully engaged. The time axis grows with the timing so the
/// shape stays readable.
pub(in crate::builtin) fn burst(timing: Timing) -> CurvePoints {
    let Timing {
        attack_ms,
        hold_ms,
        release_ms,
    } = timing;
    let span = (BURST_SPAN * (attack_ms + hold_ms + release_ms)).max(BURST_MIN_MS);
    let start = BURST_START * span;
    let stop = (BURST_STOP * span).max(start);
    let rise = |t: f64| 1.0 - (-t / attack_ms.max(f64::EPSILON)).exp();
    let peak = rise(stop - start);
    (0..=TIME_POINTS)
        .map(|step| {
            let x = step as f64 / TIME_POINTS as f64;
            let t = x * span;
            let y = if t < start {
                0.0
            } else if t < stop {
                rise(t - start)
            } else if t < stop + hold_ms {
                peak
            } else {
                let after = t - stop - hold_ms;
                peak * (-LN_1000 * after / release_ms.max(f64::EPSILON)).exp()
            };
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// Response in dB at `hz` of a second-order state-variable filter with
/// `damping` (2 is flat, near 0 rings), after the bilinear transform.
pub(in crate::builtin) fn svf_db(kind: SvfKind, cutoff: f64, damping: f64, hz: f64) -> f64 {
    let g = (std::f64::consts::PI * cutoff.min(PREVIEW_RATE * PREVIEW_TOP) / PREVIEW_RATE).tan();
    let w = (std::f64::consts::PI * hz.min(PREVIEW_RATE * PREVIEW_TOP) / PREVIEW_RATE).tan()
        / g.max(f64::EPSILON);
    let denominator = (1.0 - w * w).hypot(damping * w).max(FLOOR_GAIN);
    let numerator = match kind {
        SvfKind::LowPass => 1.0,
        SvfKind::HighPass => w * w,
        SvfKind::BandPass => damping * w,
        SvfKind::Notch => (1.0 - w * w).abs(),
    };
    to_db(numerator / denominator)
}

/// The outputs of a state-variable filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::builtin) enum SvfKind {
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

/// A response picture over [`RESPONSE_RANGE_DB`].
pub(in crate::builtin) fn response(db_at: impl Fn(f64) -> f64) -> CurvePoints {
    response_curve(RESPONSE_RANGE_DB / 2.0, db_at)
}

/// A crossover picture: each band's gain in dB as a level between its
/// splits, with a divider dipping at each split. `crossovers` are in hertz,
/// one fewer than `gains_db`, and may come in any order.
pub(in crate::builtin) fn band_split(crossovers: &[f64], gains_db: &[f64]) -> CurvePoints {
    let mut splits: Vec<f64> = crossovers.iter().map(|hz| response_x(*hz)).collect();
    splits.sort_by(f64::total_cmp);
    let level = |db: f64| (0.5 + db / RESPONSE_RANGE_DB).clamp(0.0, 1.0) as f32;
    let first = gains_db.first().copied().unwrap_or(0.0);
    let mut points = vec![[0.0, level(first)]];
    for (index, x) in splits.iter().enumerate() {
        let x = *x as f32;
        let before = level(gains_db.get(index).copied().unwrap_or(0.0));
        let after = level(gains_db.get(index + 1).copied().unwrap_or(0.0));
        let dip = before.min(after) - SPLIT_MARK;
        points.extend([[x, before], [x, dip.max(0.0)], [x, after]]);
    }
    let last = gains_db.last().copied().unwrap_or(0.0);
    points.push([1.0, level(last)]);
    points
}

/// A decay picture: `level_db(seconds)` from 0 to [`DECAY_SECONDS`] on a
/// square root time axis, from 0 dB at the top to [`DECAY_FLOOR_DB`] at
/// the bottom. `spikes` are `(seconds, dB)` reflections drawn as stems on
/// top.
pub(in crate::builtin) fn decay(
    level_db: impl Fn(f64) -> f64,
    spikes: impl IntoIterator<Item = (f64, f64)>,
) -> CurvePoints {
    let y = |db: f64| (1.0 - db / DECAY_FLOOR_DB).clamp(0.0, 1.0) as f32;
    let x_of = |seconds: f64| (seconds.max(0.0) / DECAY_SECONDS).sqrt().min(1.0);
    let mut stems: Vec<(f64, f64)> = spikes.into_iter().collect();
    stems.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut stems = stems.into_iter().peekable();
    let mut points = Vec::with_capacity(TIME_POINTS + 1);
    for step in 0..=TIME_POINTS {
        let x = step as f64 / TIME_POINTS as f64;
        let seconds = x * x * DECAY_SECONDS;
        while let Some((at, db)) = stems.next_if(|(at, _)| *at <= seconds) {
            let base = y(level_db(at));
            let stem_x = x_of(at) as f32;
            points.extend([[stem_x, base], [stem_x, y(db).max(base)], [stem_x, base]]);
        }
        points.push([x as f32, y(level_db(seconds))]);
    }
    points
}

/// Echoes `time_ms` apart as stems over [`ECHO_SPAN_MS`], the first at the
/// `mix` level and each later one down by `feedback`.
pub(in crate::builtin) fn echoes(time_ms: f64, feedback: f64, mix: f64) -> CurvePoints {
    let time_ms = time_ms.max(ECHO_SPAN_MS / ECHOES_MAX as f64);
    let count = (ECHO_SPAN_MS / time_ms) as i32;
    tap_points((1..=count).map(|echo| {
        let x = f64::from(echo) * time_ms / ECHO_SPAN_MS;
        (x, mix * feedback.powi(echo - 1))
    }))
}

/// A reverb tail at the `mix` level falling 60 dB over `decay_ms`.
pub(in crate::builtin) fn tail(decay_ms: f64, mix: f64) -> CurvePoints {
    let seconds = (decay_ms / MS_PER_SECOND).max(f64::EPSILON);
    let start = to_db(mix);
    decay(|t| start + DECAY_FLOOR_DB * t / seconds, [])
}

/// A sweep picture: an LFO swinging `centre` by `swing` (same units)
/// over [`SWEEP_CYCLES`] cycles, scaled so `top` is the top edge.
pub(in crate::builtin) fn sweep(centre: f64, swing: f64, top: f64) -> CurvePoints {
    (0..=TIME_POINTS)
        .map(|step| {
            let x = step as f64 / TIME_POINTS as f64;
            let phase = std::f64::consts::TAU * SWEEP_CYCLES * x;
            let y = (centre + swing * phase.sin()) / top.max(f64::EPSILON);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

#[cfg(test)]
mod tests;
