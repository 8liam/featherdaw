//! Drum Synth's editor: the keys each drum plays on, then its sound.

use super::{GM_CLAP, GM_CLOSED_HAT, GM_KICK, GM_OPEN_HAT, GM_RIM, GM_SNARE};
use crate::layout::{KeyMap, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, keys, slider};

/// The General MIDI stretch the kit answers on, from the low kick to the
/// high tom.
const GM_ZONE: [u8; 2] = [35, 50];
/// The compact one-octave layout, C4 to B4.
const COMPACT_ZONE: [u8; 2] = [60, 71];
/// Keys shown, a little past both zones.
const SHOWN: [u8; 2] = [35, 72];

fn kit(_: ValueOf<'_>) -> KeyMap {
    KeyMap {
        low: SHOWN[0],
        high: SHOWN[1],
        zones: vec![GM_ZONE, COMPACT_ZONE],
        marks: vec![
            GM_KICK,
            GM_RIM,
            GM_SNARE,
            GM_CLAP,
            GM_CLOSED_HAT,
            GM_OPEN_HAT,
        ],
    }
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Kit map").row([keys(kit)]),
            SectionSpec::new("Sound").params(["Tone", "Decay", "Stereo Width"]),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
