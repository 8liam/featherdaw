//! Drawbar's editor: nine faders over one cycle of the registration they
//! set, the percussion's decay, and how each rotor ramps from slow to fast
//! and back.

use super::config::*;
use super::manual::drawbar_level;
use super::params::*;
use crate::ParamId;
use crate::builtin::instrument::decay;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve, param, slider, wave,
};

fn read(value: ValueOf<'_>, index: usize) -> f64 {
    value(ParamId(index as u32))
}

/// Points `x` from 0 to 1 with `y` from `shape(x)`.
fn sample(shape: impl Fn(f64) -> f64) -> CurvePoints {
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            [x as f32, shape(x).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// One cycle at the 16' pitch of every drawbar's harmonic at its level,
/// plus the percussion harmonic when it is on, scaled to fill the height.
pub(super) fn registration_curve(value: ValueOf<'_>) -> CurvePoints {
    let levels: [f64; DRAWBARS] =
        std::array::from_fn(|bar| drawbar_level(read(value, DRAWBAR_FIRST + bar)));
    let percussion = read(value, PERCUSSION) >= 0.5;
    let perc_harmonic = PERC_HARMONICS[usize::from(read(value, PERC_HARMONIC) >= 0.5)];
    let wave = |x: f64| {
        let bars: f64 = levels
            .iter()
            .zip(&FOOTAGE_HARMONICS)
            .map(|(level, harmonic)| level * (x * harmonic * std::f64::consts::TAU).sin())
            .sum();
        let perc = if percussion {
            (x * perc_harmonic * std::f64::consts::TAU).sin()
        } else {
            0.0
        };
        bars + perc
    };
    let peak = (0..=CURVE_POINTS)
        .map(|step| wave(step as f64 / CURVE_POINTS as f64).abs())
        .fold(f64::MIN_POSITIVE, f64::max);
    sample(|x| 0.5 + 0.5 * wave(x) / peak)
}

/// The percussion envelope over the slow decay time, at its volume; flat
/// at zero when percussion is off.
pub(super) fn percussion_curve(value: ValueOf<'_>) -> CurvePoints {
    let choice = |index: usize| usize::from(read(value, index) >= 0.5);
    let on = read(value, PERCUSSION) >= 0.5;
    let level = if on {
        PERC_LEVEL[choice(PERC_VOLUME)]
    } else {
        0.0
    };
    let span = PERC_DECAY_MS[1];
    let per_ms = decay(PERC_DECAY_MS[choice(PERC_DECAY)], 1_000.0);
    sample(|x| level * per_ms.powf(x * span))
}

/// A rotor's speed over `RAMP_CURVE_SECONDS`: switched to fast at the
/// start and back to slow halfway, against the fastest setting.
fn ramp_curve(slow: f64, fast: f64, ramp_ms: f64) -> CurvePoints {
    let top = fast.max(slow).max(f64::MIN_POSITIVE);
    let half = RAMP_CURVE_SECONDS * 1_000.0 / 2.0;
    let ramp = ramp_ms.max(1.0);
    let peak = fast + (slow - fast) * (-half / ramp).exp();
    sample(|x| {
        let ms = x * RAMP_CURVE_SECONDS * 1_000.0;
        let speed = if ms < half {
            fast + (slow - fast) * (-ms / ramp).exp()
        } else {
            slow + (peak - slow) * (-(ms - half) / (ramp * BRAKE_RATIO)).exp()
        };
        speed / top
    })
}

pub(super) fn horn_curve(value: ValueOf<'_>) -> CurvePoints {
    ramp_curve(
        read(value, HORN_SLOW),
        read(value, HORN_FAST),
        read(value, HORN_RAMP),
    )
}

pub(super) fn drum_curve(value: ValueOf<'_>) -> CurvePoints {
    ramp_curve(
        read(value, DRUM_SLOW),
        read(value, DRUM_FAST),
        read(value, DRUM_RAMP),
    )
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let drawbars = SPECS[DRAWBAR_FIRST..DRAWBAR_FIRST + DRAWBARS]
        .iter()
        .map(|spec| slider(spec.0));
    LayoutSpec::new(LayoutWidth::Wide)
        .tab(
            "Organ",
            vec![
                SectionSpec::new("Drawbars")
                    .prefix("Drawbar ")
                    .row([wave(registration_curve)])
                    .row(drawbars),
                SectionSpec::new("Output").row([param("Tune"), slider("Level")]),
                SectionSpec::new("Percussion")
                    .enable("Percussion")
                    .prefix("Perc ")
                    .row([curve(percussion_curve)])
                    .params(["Perc Harmonic", "Perc Decay", "Perc Volume"]),
                SectionSpec::new("Scanner").params(["Vibrato", "Vibrato Rate"]),
                SectionSpec::new("Preamp").params(["Drive", "Tone", "Key Click", "Leakage"]),
            ],
        )
        .tab(
            "Rotary",
            vec![
                SectionSpec::new("Rotary")
                    .enable("Rotary")
                    .params(["Speed", "Balance", "Spread"]),
                SectionSpec::new("Horn")
                    .prefix("Horn ")
                    .row([curve(horn_curve)])
                    .params(["Horn Slow", "Horn Fast", "Horn Ramp"]),
                SectionSpec::new("Drum")
                    .prefix("Drum ")
                    .row([curve(drum_curve)])
                    .params(["Drum Slow", "Drum Fast", "Drum Ramp"]),
            ],
        )
}
