//! The drum pads editor: kit settings, then the pads four to a tab, each
//! with its envelope.

use super::config::PAD_COUNT;
use super::pad_param;
use crate::layout::{KeyMap, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, envelope, keys};

/// The Key field of a pad.
const KEY_FIELD: usize = 0;
/// Keys shown either side of the lowest and highest pad keys.
const KEY_MARGIN: u8 = 2;

/// Every pad's key, marked on the keyboard they span.
fn kit(value: ValueOf<'_>) -> KeyMap {
    let marks: Vec<u8> = (0..PAD_COUNT)
        .map(|pad| value(pad_param(pad, KEY_FIELD)).round().clamp(0.0, 127.0) as u8)
        .collect();
    let low = marks.iter().copied().min().unwrap_or(0);
    let high = marks.iter().copied().max().unwrap_or(0);
    KeyMap {
        low: low.saturating_sub(KEY_MARGIN),
        high: high.saturating_add(KEY_MARGIN).min(127),
        zones: Vec::new(),
        marks,
    }
}

const PADS_PER_TAB: usize = 4;

fn pad(index: usize) -> SectionSpec {
    let prefix = format!("Pad {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([
            field("Key"),
            field("Tune"),
            field("Gain"),
            field("Pan"),
            field("Choke Group"),
        ])
        .row([envelope(&prefix)])
        .row(adsr(&prefix))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![
        SectionSpec::new("Kit map").row([keys(kit)]),
        SectionSpec::new("Kit").params(["One Shot", "Level"]),
    ];
    (0..PAD_COUNT).step_by(PADS_PER_TAB).fold(
        LayoutSpec::new(LayoutWidth::Wide).tab("Main", main),
        |spec, first| {
            let last = (first + PADS_PER_TAB).min(PAD_COUNT);
            spec.tab(
                format!("Pads {}-{last}", first + 1),
                (first..last).map(pad).collect(),
            )
        },
    )
}
