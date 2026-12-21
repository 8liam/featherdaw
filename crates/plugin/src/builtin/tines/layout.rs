//! Tines' editor: the struck waveform shows the tine and tonebar mix with
//! the pickup's bark, and the tremolo curve shows the left side's gain.

use super::config::*;
use super::fx::tremolo_gains;
use super::params::*;
use super::voice::{Pickup, strike};
use crate::ParamId;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve, param, slider,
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

/// One cycle of a full-velocity strike, scaled to fill the height. The bell
/// is drawn at the seventh harmonic so the cycle closes.
pub(super) fn strike_curve(value: ValueOf<'_>) -> CurvePoints {
    let pickup = Pickup::new(read(value, BARK), read(value, PICKUP) * PICKUP_BIAS, 1.0);
    let tine = read(value, TINE);
    let bell = read(value, BELL);
    let wave = |x: f64| strike(&pickup, tine, bell, x, (x * BELL_RATIO.round()).fract());
    let peak = (0..=CURVE_POINTS)
        .map(|step| wave(step as f64 / CURVE_POINTS as f64).abs())
        .fold(f64::MIN_POSITIVE, f64::max);
    sample(|x| 0.5 + 0.5 * wave(x) / peak)
}

/// The left side's tremolo gain over two cycles.
pub(super) fn tremolo_curve(value: ValueOf<'_>) -> CurvePoints {
    let depth = read(value, TREMOLO);
    let autopan = read(value, TREMOLO_MODE) >= AUTOPAN - 0.5;
    sample(|x| tremolo_gains(depth, autopan, x * CURVE_CYCLES)[0])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Tine")
                .row([curve(strike_curve)])
                .params(["Tine", "Bark", "Pickup", "Hammer"]),
            SectionSpec::new("Bell")
                .prefix("Bell ")
                .params(["Bell", "Bell Decay"]),
            SectionSpec::new("Envelope").params(["Velocity", "Decay", "Release", "Release Noise"]),
            SectionSpec::new("Tremolo")
                .prefix("Tremolo ")
                .row([curve(tremolo_curve)])
                .params(["Tremolo", "Tremolo Rate", "Tremolo Mode"]),
            SectionSpec::new("Amp").params(["Drive", "Tone", "Chorus", "Chorus Rate"]),
            SectionSpec::new("Output").row([param("Tune"), slider("Level")]),
        ],
    )
}
