//! Slackline's controls. The curve editor and the slot banks above them are
//! drawn by the editor itself.

use super::config::*;
use crate::layout::{LayoutSpec, LayoutWidth, MeterSet, SectionSpec, meters};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Slots").params([TIME_SLOT_NAME, VOLUME_SLOT_NAME]),
            SectionSpec::new("Cycle").params([LENGTH_NAME, TRIGGER_NAME]),
            SectionSpec::new("Mix").params([TIME_MIX_NAME, VOLUME_MIX_NAME]),
            SectionSpec::new("Smoothing").params([CROSSFADE_NAME, ATTACK_NAME, RELEASE_NAME]),
            SectionSpec::new("MIDI").params([
                TIME_KEY_NAME,
                VOLUME_KEY_NAME,
                HOLD_NAME,
                LATCH_NAME,
                VELOCITY_NAME,
            ]),
            SectionSpec::new("Level").row([meters(MeterSet::LEVELS)]),
        ],
    )
}
