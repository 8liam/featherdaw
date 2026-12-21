//! A/B compare: two unsaved setups of one editor to switch between.

use gpui::{App, Context};
use studio_plugin::ProcessorConfig;
use studio_state::AppState;

use super::types::ParamEditor;
use crate::presets;

/// One of the two compare slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Slot {
    /// The slot an editor opens on.
    #[default]
    A,
    /// The other slot.
    B,
}

impl Slot {
    fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

/// The two setups. The active slot's setup is the one playing; the other
/// slot keeps what it held when the editor last switched away from it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Compare {
    pub(crate) active: Slot,
    a: Option<ProcessorConfig>,
    b: Option<ProcessorConfig>,
}

impl Compare {
    fn slot_mut(&mut self, slot: Slot) -> &mut Option<ProcessorConfig> {
        match slot {
            Slot::A => &mut self.a,
            Slot::B => &mut self.b,
        }
    }

    /// Switches to `slot`: the playing setup goes into the active slot, and
    /// the setup `slot` holds comes back. An empty slot starts as a copy.
    /// Returns the setup to play, if it changes.
    pub(crate) fn switch(
        &mut self,
        slot: Slot,
        playing: ProcessorConfig,
    ) -> Option<ProcessorConfig> {
        if slot == self.active {
            return None;
        }
        *self.slot_mut(self.active) = Some(playing.clone());
        self.active = slot;
        let stored = self.slot_mut(slot).get_or_insert(playing.clone()).clone();
        (stored != playing).then_some(stored)
    }

    /// Puts the playing setup into the other slot too.
    pub(crate) fn copy_to_other(&mut self, playing: ProcessorConfig) {
        let other = self.active.other();
        *self.slot_mut(other) = Some(playing);
    }
}

fn playing(editor: &ParamEditor, cx: &App) -> Option<ProcessorConfig> {
    AppState::global(cx)
        .project
        .read(cx)
        .project()
        .processor(editor.key)
        .cloned()
}

impl ParamEditor {
    /// Switches the compare slot, as one undo step when the sound changes.
    pub(super) fn compare(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let Some(current) = playing(self, cx) else {
            return;
        };
        if let Some(config) = self.ab.switch(slot, current)
            && let Err(error) = presets::set_config(self.key, config, presets::COMPARE, cx)
        {
            super::presets::hint(error, cx);
        }
        cx.notify();
    }

    /// Copies the playing setup into the other compare slot.
    pub(super) fn copy_compare(&mut self, cx: &mut Context<Self>) {
        if let Some(current) = playing(self, cx) {
            self.ab.copy_to_other(current);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use studio_plugin::{ParamId, ProcessorId};

    use super::*;

    fn config(value: f64) -> ProcessorConfig {
        let mut config = ProcessorConfig::new(ProcessorId::new("openstudio.synth"));
        config.state.set_param(ParamId(0), Some(value));
        config
    }

    #[test]
    fn switching_keeps_each_slot() {
        let mut compare = Compare::default();
        assert_eq!(compare.switch(Slot::A, config(1.0)), None);
        // B starts as a copy of A, so nothing changes.
        assert_eq!(compare.switch(Slot::B, config(1.0)), None);
        assert_eq!(compare.active, Slot::B);
        // Tweak B, go back to A: A's setup returns.
        assert_eq!(compare.switch(Slot::A, config(2.0)), Some(config(1.0)));
        assert_eq!(compare.switch(Slot::B, config(1.0)), Some(config(2.0)));
        compare.copy_to_other(config(3.0));
        assert_eq!(compare.switch(Slot::A, config(3.0)), None);
    }
}
