//! Shift's editor: the two envelopes with their curves, then the custom
//! points of each on their own tabs.

use super::config::*;
use super::presets::{TIME_PRESETS, VOLUME_PRESETS, time_shape, volume_shape};
use super::shape::{Point, Shape};
use super::shift::{Envelope, point_id};
use crate::layout::{CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve};
use crate::param::ParamId;

/// Samples drawn across one cycle.
const CURVE_SAMPLES: usize = 128;
/// Custom points shown side by side on a points tab row.
const POINTS_PER_ROW: usize = 2;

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
                SectionSpec::new("Global").params([
                    MIX_NAME,
                    ATTACK_NAME,
                    RELEASE_NAME,
                    CROSSFADE_NAME,
                ]),
            ],
        )
        .tab("Time points", vec![points(Envelope::Time)])
        .tab("Volume points", vec![points(Envelope::Volume)])
}
