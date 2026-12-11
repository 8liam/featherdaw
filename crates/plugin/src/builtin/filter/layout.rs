//! The filter's editor: shared controls, then one tab per slot.

use super::config::{SLOT_COUNT, SLOT_NAMES};
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

/// Mode, cutoff and resonance names of the first slot, the original filter's.
const FIRST_SLOT: [&str; 3] = ["Mode", "Cutoff", "Resonance"];

fn slot_sections(slot: usize) -> Vec<SectionSpec> {
    let names = SLOT_NAMES[slot];
    let prefix = format!("Slot {} ", slot + 1);
    let filter: Vec<&str> = if slot == 0 {
        FIRST_SLOT.to_vec()
    } else {
        names[..3].to_vec()
    };
    vec![
        SectionSpec::new("Filter")
            .prefix(prefix.clone())
            .params(filter),
        SectionSpec::new("Envelope")
            .prefix(format!("{prefix}env "))
            .params(names[3..6].to_vec()),
        SectionSpec::new("LFO")
            .prefix(format!("{prefix}LFO "))
            .params(names[6..9].to_vec()),
    ]
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut spec = LayoutSpec::new(LayoutWidth::Medium);
    for slot in 0..SLOT_COUNT {
        let mut sections = slot_sections(slot);
        if slot == 0 {
            sections.insert(
                0,
                SectionSpec::new("Global").params(["Slots", "Drive", "Mix"]),
            );
        }
        spec = spec.tab(format!("Slot {}", slot + 1), sections);
    }
    spec
}
