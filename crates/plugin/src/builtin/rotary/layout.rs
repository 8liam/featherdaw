//! Rotary's editor: how each rotor spins up and brakes, and where the
//! crossover splits the drum from the horn at the current balance.

use super::config::*;
use super::rotary::{Speeds, weights};
use crate::builtin::display::{band_split, read, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve, param,
    response as response_graph,
};

/// A rotor's speed over `RAMP_CURVE_SECONDS`: switched to fast at the
/// start and back to slow halfway, against the top of the fast range.
pub(super) fn ramp_curve(speeds: Speeds) -> CurvePoints {
    let top = FAST_RANGE.1;
    let half = RAMP_CURVE_SECONDS * MS_PER_SECOND / 2.0;
    let ramp = speeds.ramp_ms.max(1.0);
    let (slow, fast) = (speeds.slow, speeds.fast);
    let peak = fast + (slow - fast) * (-half / ramp).exp();
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let ms = x * RAMP_CURVE_SECONDS * MS_PER_SECOND;
            let speed = if ms < half {
                fast + (slow - fast) * (-ms / ramp).exp()
            } else {
                slow + (peak - slow) * (-(ms - half) / (ramp * BRAKE_RATIO)).exp()
            };
            [x as f32, (speed / top).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

fn speeds(value: ValueOf<'_>, ids: [u32; 3]) -> Speeds {
    let [slow, fast, ramp_ms] = ids.map(|id| read(value, id));
    Speeds {
        slow,
        fast,
        ramp_ms,
    }
}

pub(super) fn horn_curve(value: ValueOf<'_>) -> CurvePoints {
    ramp_curve(speeds(value, [HORN_SLOW, HORN_FAST, HORN_RAMP]))
}

pub(super) fn drum_curve(value: ValueOf<'_>) -> CurvePoints {
    ramp_curve(speeds(value, [DRUM_SLOW, DRUM_FAST, DRUM_RAMP]))
}

/// The drum's and the horn's levels either side of the crossover.
pub(super) fn split_curve(value: ValueOf<'_>) -> CurvePoints {
    let [horn, drum] = weights(read(value, BALANCE));
    band_split(&[read(value, CROSSOVER)], &[to_db(drum), to_db(horn)])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium)
        .tab(
            "Main",
            vec![
                SectionSpec::new("Speed")
                    .row([curve(horn_curve), curve(drum_curve)])
                    .params([FAST_NAME, DRIVE_NAME]),
                SectionSpec::new("Cabinet")
                    .row([response_graph(split_curve)])
                    .params([CROSSOVER_NAME, BALANCE_NAME]),
                SectionSpec::new("Mics").params([
                    DOPPLER_NAME,
                    AMPLITUDE_NAME,
                    DISTANCE_NAME,
                    SPREAD_NAME,
                ]),
                SectionSpec::new("Output").row([param(MIX_NAME), param(OUTPUT_NAME)]),
            ],
        )
        .tab(
            "Rotors",
            vec![
                SectionSpec::new("Horn").params([HORN_SLOW_NAME, HORN_FAST_NAME, HORN_RAMP_NAME]),
                SectionSpec::new("Drum").params([DRUM_SLOW_NAME, DRUM_FAST_NAME, DRUM_RAMP_NAME]),
            ],
        )
}
