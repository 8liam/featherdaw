//! Shift's editor: the two envelopes with their curves, then the custom
//! points of each on their own tabs, and the step gate on its own.

use super::config::*;
use super::gate::{Gate, step_id};
use super::presets::{TIME_PRESETS, VOLUME_PRESETS, time_shape, volume_shape};
use super::shape::{Point, Shape};
use super::shift::{Envelope, point_id};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, curve, meters, param,
};
use crate::param::ParamId;

/// Samples drawn across one cycle.
const CURVE_SAMPLES: usize = 128;
/// Custom points shown side by side on a points tab row.
const POINTS_PER_ROW: usize = 2;
/// Gate steps shown side by side on a steps row.
const STEPS_PER_ROW: usize = 4;
/// Samples drawn across each gate step.
const SAMPLES_PER_STEP: usize = 8;

/// The shape `envelope` plays now, sampled across one cycle.
fn sample(envelope: Envelope, value: ValueOf<'_>) -> CurvePoints {
    let (preset, tension, count) = match envelope {
        Envelope::Time => (TIME_PRESET, TIME_TENSION, TIME_POINTS),
        Envelope::Volume => (VOLUME_PRESET, VOLUME_TENSION, VOLUME_POINTS),
    };
    let read = |id: u32| value(ParamId(id));
    let slot = read(preset).round().max(0.0) as usize;
    let mut shape = Shape::default();
    match (envelope, slot.checked_sub(CUSTOM_SLOT + 1)) {
        (Envelope::Time, Some(index)) if index < TIME_PRESETS.len() => {
            time_shape(TIME_PRESETS[index].1, &mut shape);
        }
        (Envelope::Volume, Some(index)) if index < VOLUME_PRESETS.len() => {
            volume_shape(VOLUME_PRESETS[index].1, &mut shape);
        }
        _ => {
            let used = (read(count).round().max(0.0) as usize).min(CUSTOM_POINTS);
            for index in 0..used {
                let field = |field: u32| read(point_id(envelope, index, field)) as f32;
                shape.push(Point::bent(
                    field(POINT_X),
                    field(POINT_Y),
                    field(POINT_TENSION),
                ));
            }
        }
    }
    let extra = read(tension) as f32;
    (0..=CURVE_SAMPLES)
        .map(|step| {
            let x = step as f32 / CURVE_SAMPLES as f32;
            [x, shape.value(x, extra)]
        })
        .collect()
}

fn time_curve(value: ValueOf<'_>) -> CurvePoints {
    sample(Envelope::Time, value)
}

fn volume_curve(value: ValueOf<'_>) -> CurvePoints {
    sample(Envelope::Volume, value)
}

/// The gate's gain across one pattern, ignoring swing and depth so every
/// step reads at its own level.
fn gate_curve(value: ValueOf<'_>) -> CurvePoints {
    let mut gate = Gate::default();
    let ids = (0..GATE_MAX_STEPS)
        .flat_map(|index| [step_id(index, STEP_ON), step_id(index, STEP_LEVEL)])
        .chain([GATE_STEPS, GATE_RATE]);
    for id in ids {
        gate.set(id, value(ParamId(id)));
    }
    let samples = gate.steps() * SAMPLES_PER_STEP;
    let pattern_beats = gate.steps() as f64 * gate.step_beats();
    (0..=samples)
        .map(|sample| {
            let x = sample as f32 / samples as f32;
            // Read just inside each sample so the last one stays in the pattern.
            let beat = (f64::from(x) * pattern_beats).min(pattern_beats * (1.0 - f64::EPSILON));
            [x, gate.gain(beat)]
        })
        .collect()
}

/// The step gate: its settings, the pattern curve, then the steps.
fn gate() -> Vec<SectionSpec> {
    let settings = SectionSpec::new("Gate".to_owned())
        .row([curve(gate_curve)])
        .params([
            GATE_NAME,
            GATE_STEPS_NAME,
            GATE_RATE_NAME,
            GATE_DEPTH_NAME,
            GATE_SWING_NAME,
        ]);
    let mut steps = SectionSpec::new("Steps".to_owned()).prefix(format!("{STEP_PREFIX} "));
    let indices: Vec<usize> = (0..GATE_MAX_STEPS).collect();
    for chunk in indices.chunks(STEPS_PER_ROW) {
        steps = steps.params(chunk.iter().flat_map(|index| {
            [STEP_ON_SUFFIX, STEP_LEVEL_SUFFIX]
                .map(|suffix| format!("{STEP_PREFIX} {} {suffix}", index + 1))
        }));
    }
    vec![settings, steps]
}

/// The custom points of `envelope`, two points to a row.
fn points(envelope: Envelope) -> SectionSpec {
    let prefix = envelope.prefix();
    let draw = match envelope {
        Envelope::Time => time_curve,
        Envelope::Volume => volume_curve,
    };
    let mut section = SectionSpec::new(format!("{prefix} points"))
        .prefix(format!("{prefix} "))
        .row([curve(draw)]);
    let indices: Vec<usize> = (0..CUSTOM_POINTS).collect();
    for chunk in indices.chunks(POINTS_PER_ROW) {
        section = section.params(chunk.iter().flat_map(|index| {
            [POINT_X_SUFFIX, POINT_Y_SUFFIX, POINT_TENSION_SUFFIX]
                .map(|suffix| format!("{prefix} {} {suffix}", index + 1))
        }));
    }
    section
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let lane = |title: &str, draw, names: [&'static str; 4]| {
        SectionSpec::new(title.to_owned())
            .prefix(format!("{title} "))
            .row([curve(draw)])
            .params(names)
    };
    LayoutSpec::new(LayoutWidth::Wide)
        .tab(
            "Main",
            vec![
                lane(
                    TIME_POINT_PREFIX,
                    time_curve,
                    [
                        TIME_PRESET_NAME,
                        TIME_LENGTH_NAME,
                        TIME_TENSION_NAME,
                        TIME_POINTS_NAME,
                    ],
                ),
                lane(
                    VOLUME_POINT_PREFIX,
                    volume_curve,
                    [
                        VOLUME_PRESET_NAME,
                        VOLUME_LENGTH_NAME,
                        VOLUME_TENSION_NAME,
                        VOLUME_POINTS_NAME,
                    ],
                ),
                SectionSpec::new("Global").row([
                    meters(MeterSet::LEVELS),
                    param(MIX_NAME),
                    param(ATTACK_NAME),
                    param(RELEASE_NAME),
                    param(CROSSFADE_NAME),
                ]),
            ],
        )
        .tab("Time points", vec![points(Envelope::Time)])
        .tab("Volume points", vec![points(Envelope::Volume)])
        .tab("Gate", gate())
}
