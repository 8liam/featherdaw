//! The loop slicer's editor: playback settings, then the slices sixteen to
//! a tab.

use super::config::MAX_SLICES;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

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
        ])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![
        SectionSpec::new("Playback").params(["Base Key (MIDI)", "Cut Itself", "Chop Mode"]),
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
