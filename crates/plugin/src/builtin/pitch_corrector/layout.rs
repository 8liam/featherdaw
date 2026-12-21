//! The pitch corrector's editor. The pitch display and the note keyboard
//! come from the controller's readout; the custom scale's switches also get
//! a tab of their own. The target section picks scale or MIDI notes.

use super::config::NOTE_PARAM_NAMES;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium)
        .tab(
            "Main",
            vec![
                SectionSpec::new("Target").params(["Target", "No note"]),
                SectionSpec::new("Scale").params(["Key", "Scale", "Range", "Reference"]),
                SectionSpec::new("Correction").params([
                    "Speed",
                    "Humanize",
                    "Keep formants",
                    "Low latency",
                ]),
                SectionSpec::new("Output").params(["Mix"]),
            ],
        )
        .tab(
            "Notes",
            vec![SectionSpec::new("Custom scale").params(NOTE_PARAM_NAMES)],
        )
}
