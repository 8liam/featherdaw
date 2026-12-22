//! The ducker's editor: the duck curve over one cycle, with the playhead
//! the controller reports, and the custom points on their own tab, where
//! they are dragged on the curve.

use super::config::*;
use super::curve::DuckCurve;
use super::ducker::point_id;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, curve, gain_meters,
    meters, param, point_curve,
};
use crate::param::ParamId;

/// The volume across one cycle at the current settings, 1 at the top.
pub(super) fn duck_curve(value: ValueOf<'_>) -> CurvePoints {
    let shape = value(ParamId(SHAPE)).round().max(0.0) as usize;
    let depth = value(ParamId(DEPTH)).clamp(DEPTH_RANGE.0, DEPTH_RANGE.1) as f32;
    cycle_curve(value, shape, depth)
}

/// The custom shape at full depth, whatever the shape setting: it passes
/// through each point at its time and level, so the points can be dragged
/// on it.
pub(super) fn custom_curve(value: ValueOf<'_>) -> CurvePoints {
    cycle_curve(value, SHAPE_CUSTOM, DEPTH_RANGE.1 as f32)
}

/// The volume across one cycle in `shape` at `depth`.
fn cycle_curve(value: ValueOf<'_>, shape: usize, depth: f32) -> CurvePoints {
    let read = |id: u32| value(ParamId(id));
    let mut points = [[0.0_f32; 2]; CUSTOM_POINTS];
    for (index, point) in points.iter_mut().enumerate() {
        *point = [0, 1].map(|field| read(point_id(index, field)) as f32);
    }
    let mut duck = DuckCurve {
        shape,
        tension: read(TENSION) as f32,
        points,
    };
    duck.sort();
    (0..=CURVE_POINTS)
        .map(|step| {
            let phase = step as f32 / CURVE_POINTS as f32;
            let level = duck.level(phase.min(1.0 - f32::EPSILON));
            [phase, 1.0 - depth * (1.0 - level)]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut custom = vec![SectionSpec::new("Custom shape").row([
        point_curve(custom_curve, POINT_NAMES),
        gain_meters(METER_LABELS.len()),
    ])];
    custom.extend(POINT_NAMES.iter().enumerate().map(|(index, names)| {
        let title = format!("Point {}", index + 1);
        SectionSpec::new(title.clone())
            .prefix(format!("{title} "))
            .params(names.iter().copied())
    }));
    LayoutSpec::new(LayoutWidth::Medium)
        .tab(
            "Main",
            vec![
                SectionSpec::new("Curve")
                    .row([
                        curve(duck_curve),
                        gain_meters(METER_LABELS.len()),
                        meters(MeterSet::LEVELS),
                    ])
                    .params([SHAPE_NAME, RATE_NAME, DEPTH_NAME, TENSION_NAME]),
                SectionSpec::new("Trigger")
                    .row([
                        param(MODE_NAME).label("Source"),
                        param(THRESHOLD_NAME),
                        param(OFFSET_NAME),
                    ])
                    .params([ATTACK_NAME, RELEASE_NAME]),
            ],
        )
        .tab("Custom", custom)
}
