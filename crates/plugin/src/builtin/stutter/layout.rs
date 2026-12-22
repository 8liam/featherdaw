//! Reelcut's editor: the selected pattern's volume and time curves, drawn on
//! by clicking, above the pattern, output and MIDI note controls.

use super::config::*;
use super::patterns::{CurvePoint, StutterPattern, StutterPatterns, curve_problem};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, editable, meters, param,
};
use crate::param::ParamId;
use crate::state::StateBlob;

/// Which curve of a pattern.
#[derive(Clone, Copy)]
enum Lane {
    Volume,
    Time,
}

impl Lane {
    fn of(self, pattern: &StutterPattern) -> &[CurvePoint] {
        match self {
            Self::Volume => &pattern.volume,
            Self::Time => &pattern.time,
        }
    }
}

/// The pattern the editor shows: the one the Pattern parameter selects.
fn selected(value: ValueOf<'_>) -> usize {
    (value(ParamId(PATTERN)).round().max(0.0) as usize).min(PATTERN_COUNT - 1)
}

fn bank(blob: &[u8]) -> StutterPatterns {
    StutterPatterns::from_blob(&StateBlob(blob.to_vec())).unwrap_or_default()
}

fn read(lane: Lane, blob: &[u8], value: ValueOf<'_>) -> CurvePoints {
    bank(blob)
        .get(selected(value))
        .map(|pattern| lane.of(pattern).to_vec())
        .unwrap_or_default()
}

fn write(lane: Lane, blob: &[u8], value: ValueOf<'_>, points: &[[f32; 2]]) -> Option<Vec<u8>> {
    if curve_problem(points).is_some() {
        return None;
    }
    let mut bank = bank(blob);
    let points = Some(points.to_vec());
    let (volume, time) = match lane {
        Lane::Volume => (points, None),
        Lane::Time => (None, points),
    };
    bank.set(selected(value), volume, time)
        .then(|| bank.to_blob().0)
}

fn volume_read(blob: &[u8], value: ValueOf<'_>) -> CurvePoints {
    read(Lane::Volume, blob, value)
}

fn volume_write(blob: &[u8], value: ValueOf<'_>, points: &[[f32; 2]]) -> Option<Vec<u8>> {
    write(Lane::Volume, blob, value, points)
}

fn time_read(blob: &[u8], value: ValueOf<'_>) -> CurvePoints {
    read(Lane::Time, blob, value)
}

fn time_write(blob: &[u8], value: ValueOf<'_>, points: &[[f32; 2]]) -> Option<Vec<u8>> {
    write(Lane::Time, blob, value, points)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Volume").row([editable(volume_read, volume_write)]),
            SectionSpec::new("Time").row([editable(time_read, time_write)]),
            SectionSpec::new("Pattern").params([PATTERN_NAME, LENGTH_NAME, TRIGGER_NAME]),
            SectionSpec::new("Output").row([
                meters(MeterSet::LEVELS),
                param(MIX_NAME),
                param(SMOOTH_NAME),
            ]),
            SectionSpec::new("MIDI").params([BASE_NOTE_NAME, HOLD_NAME, LATCH_NAME, VELOCITY_NAME]),
        ],
    )
}

#[cfg(test)]
pub(super) fn lanes() -> [(crate::layout::BlobCurveFn, crate::layout::BlobWriteFn); 2] {
    [(volume_read, volume_write), (time_read, time_write)]
}
