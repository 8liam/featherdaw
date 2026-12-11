//! The EQ's editor: one section per band, with its on switch in the heading.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, slider};

/// Band names; cuts have no gain.
const BANDS: [(&str, bool); 7] = [
    ("Low cut", false),
    ("Low shelf", true),
    ("Peak 1", true),
    ("Peak 2", true),
    ("Peak 3", true),
    ("High shelf", true),
    ("High cut", false),
];

fn band((name, gain): (&str, bool)) -> SectionSpec {
    let field = |field: &str| format!("{name} {field}");
    let fields = if gain {
        vec![field("freq"), field("gain"), field("Q")]
    } else {
        vec![field("freq"), field("Q")]
    };
    SectionSpec::new(name.to_owned())
        .prefix(format!("{name} "))
        .enable(field("on"))
        .params(fields)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections: Vec<SectionSpec> = BANDS.map(band).into();
    sections.push(SectionSpec::new("Output").row([slider("Output")]));
    LayoutSpec::new(LayoutWidth::Medium).tab("Main", sections)
}
