//! Dust Deck's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Motion").params([
                "Wow",
                "Wow rate",
                "Flutter",
                "Flutter rate",
                "Stereo wobble",
            ]),
            SectionSpec::new("Tape").params(["Tape speed", "Saturation", "Head bump", "Hiss"]),
            SectionSpec::new("Vinyl").params([
                "Crackle",
                "Crackle density",
                "Dust",
                "Pops",
                "Rumble",
            ]),
            SectionSpec::new("Output").params(["Wear", "Output", "Mix"]),
        ],
    )
}
