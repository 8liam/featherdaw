//! The loop slicer's editor: playback settings, then the slices sixteen to
//! a tab.

use super::super::instrument::param_id;
use super::GLOBALS;
use super::config::MAX_SLICES;
use crate::ParamId;
use crate::layout::{KeyMap, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, keys};

const BASE_KEY: ParamId = param_id(&GLOBALS, "Base Key (MIDI)");
/// Slice keys shown above the base key, one row of a pad controller.
const SHOWN_SLICES: u8 = 16;

/// The base key marked, with the first slices' keys shaded above it.
fn slices(value: ValueOf<'_>) -> KeyMap {
    let base = value(BASE_KEY).round().clamp(0.0, 127.0) as u8;
    let last = base.saturating_add(SHOWN_SLICES - 1).min(127);
    KeyMap {
        low: base.saturating_sub(2),
        high: last.saturating_add(2).min(127),
        zones: vec![[base, last]],
        marks: vec![base],
    }
}

const SLICES_PER_TAB: usize = 16;

fn slice(index: usize) -> SectionSpec {
    let prefix = format!("Slice {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([
            field("Pitch"),
            field("Fine"),
            field("Formant"),
            field("Gain"),
            field("Pan"),
            field("Reverse"),
            field("Stretch"),
            field("Attack"),
            field("Release"),
            field("Fade Out"),
            field("Cut Group"),
        ])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![
        SectionSpec::new("Playback").row([keys(slices)]).params([
            "Base Key (MIDI)",
            "Cut Itself",
            "Chop Mode",
        ]),
        SectionSpec::new("Envelope").params(["Attack", "Release"]),
        SectionSpec::new("Output").params(["Level"]),
    ];
    (0..MAX_SLICES).step_by(SLICES_PER_TAB).fold(
        LayoutSpec::new(LayoutWidth::Wide).tab("Main", main),
        |spec, first| {
            let last = (first + SLICES_PER_TAB).min(MAX_SLICES);
            spec.tab(
                format!("{}-{last}", first + 1),
                (first..last).map(slice).collect(),
            )
        },
    )
}
