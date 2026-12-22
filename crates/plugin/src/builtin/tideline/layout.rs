//! Tideline's controls: the global page, then one page per band. The app
//! draws its own graph and shows the page of the selected band under it.

use super::config::*;
use super::view::static_response;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, analyzer};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![
        SectionSpec::new("Response").row([analyzer(static_response)]),
        SectionSpec::new("Global").params([OUTPUT_NAME, PHASE_NAME]),
    ];
    let spec = LayoutSpec::new(LayoutWidth::Wide).tab("Main", main);
    BAND_NAMES
        .iter()
        .enumerate()
        .fold(spec, |spec, (index, names)| {
            let title = format!("Band {}", index + 1);
            let pick = |params: &[u32]| {
                params
                    .iter()
                    .map(|param| names[*param as usize])
                    .collect::<Vec<_>>()
            };
            let filter = SectionSpec::new(format!("{title} filter"))
                .prefix(format!("{title} "))
                .enable(names[ON as usize])
                .params(pick(&[FREQ, GAIN, Q]))
                .params(pick(&[SHAPE, SLOPE, CHANNEL]));
            let dynamics = SectionSpec::new("Dynamics")
                .prefix(format!("{title} "))
                .params(pick(&[THRESHOLD, RATIO, ATTACK, RELEASE, RANGE]))
                .params(pick(&[DYNAMICS, KEY]));
            spec.tab(title, vec![filter, dynamics])
        })
}
