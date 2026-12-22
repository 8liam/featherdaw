//! The EQ's editor: the response curve over the live spectrum with the
//! meters, then one section per band, with its on switch in the heading.

use super::config::BAND_NAMES;
use super::response::response_curve;
use crate::layout::{LayoutSpec, LayoutWidth, MeterSet, SectionSpec, analyzer, meters, param};

/// Name prefix of each band's parameters: the band name and a space.
fn band(names: &[&'static str; 6]) -> SectionSpec {
    let [freq, gain, q, on, kind, slope] = *names;
    let title = freq.trim_end_matches(" freq");
    SectionSpec::new(title.to_owned())
        .prefix(format!("{title} "))
        .enable(on)
        .params([kind, slope])
        .params([freq, gain, q])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![SectionSpec::new("Response").row([
        analyzer(response_curve),
        meters(MeterSet::LEVELS),
        param("Output"),
    ])];
    sections.extend(BAND_NAMES.iter().map(band));
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
