//! The reverb's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Room").params([
                "Mode",
                "Size",
                "Decay",
                "Decay scale",
                "Diffusion",
                "Freeze",
            ]),
            SectionSpec::new("Shimmer").params(["Shimmer", "Shimmer pitch"]),
            SectionSpec::new("Damping").params(["Damping", "Low damping"]),
            SectionSpec::new("Space").params(["Predelay", "Predelay sync", "Width"]),
            SectionSpec::new("Modulation")
                .prefix("Mod ")
                .params(["Mod depth", "Mod rate"]),
            SectionSpec::new("Output").params(["Early", "Late", "Mix"]),
        ],
    )
}
