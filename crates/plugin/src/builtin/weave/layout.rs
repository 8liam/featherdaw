//! The controls under the graph editor.

use super::config::*;
use crate::layout::{LayoutSpec, LayoutWidth, MeterSet, SectionSpec, knob, meters};
use crate::param::ParamDescriptor;

/// The macros in two rows, then the output. The macros carry the names the
/// user gave them, so the layout follows the parameter list.
pub(in crate::builtin) fn layout(params: &[ParamDescriptor]) -> LayoutSpec {
    let split = params.partition_point(|param| param.id.0 < OUTPUT);
    let (macros, rest) = params.split_at(split);
    let section = macros
        .chunks(MACROS_PER_ROW)
        .fold(SectionSpec::new("Macros"), |section, row| {
            section.row(row.iter().map(|param| knob(param.name.clone())))
        });
    let output = SectionSpec::new("Output")
        .row([meters(MeterSet::LEVELS)])
        .row(rest.iter().map(|param| knob(param.name.clone())));
    LayoutSpec::new(LayoutWidth::Wide).tab("Chain", vec![section, output])
}
