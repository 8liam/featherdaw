//! Step Bass's editor: the voice, then the pattern in two halves.

use super::config::STEPS;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, slider};

const STEP_FIELDS: [&str; 4] = ["Note", "On", "Accent", "Slide"];

/// Steps `first` to `first + STEPS / 2 - 1`, one row per field.
fn steps(first: usize) -> SectionSpec {
    let last = first + STEPS / 2 - 1;
    STEP_FIELDS.iter().fold(
        SectionSpec::new(format!("Steps {first}-{last}")).prefix("Step "),
        |section, field| section.params((first..=last).map(|step| format!("Step {step} {field}"))),
    )
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide)
        .tab(
            "Voice",
            vec![
                SectionSpec::new("Oscillator").params(["Wave", "Tune", "Slide", "Drive"]),
                SectionSpec::new("Filter").params([
                    "Cutoff",
                    "Resonance",
                    "Env Mod",
                    "Decay",
                    "Accent",
                ]),
                SectionSpec::new("Output").row([slider("Level")]),
            ],
        )
        .tab(
            "Sequencer",
            vec![
                SectionSpec::new("Sequencer").params(["Sequencer", "Step Rate", "Length", "Gate"]),
                steps(1),
                steps(STEPS / 2 + 1),
            ],
        )
}
