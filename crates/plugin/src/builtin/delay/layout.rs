//! The delay's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Time").params(["Time", "Sync", "Ping-pong", "Stereo offset"]),
            SectionSpec::new("Feedback").prefix("Feedback ").params([
                "Feedback",
                "Feedback low-pass",
                "Feedback high-pass",
                "Feedback resonance",
            ]),
            SectionSpec::new("Character").params(["Diffusion", "Smear", "Drive"]),
            SectionSpec::new("Modulation")
                .prefix("Mod ")
                .params(["Mod rate", "Mod depth"]),
            SectionSpec::new("Output").params(["Ducking", "Mix"]),
        ],
    )
}
