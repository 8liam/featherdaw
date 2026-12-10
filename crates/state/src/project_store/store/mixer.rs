//! Mixer send helpers. Each call is one undo step.

use gpui::Context;
use studio_core::{Edit, EditError, MixerSend, MixerTrackIndex};

use super::ProjectStore;
use crate::error::StateError;

impl ProjectStore {
    /// Adds a send from `track` into `to`, or changes its level if it exists.
    /// Fails with `EditError::MixerCycle` when the send would close a loop.
    pub fn set_mixer_send(
        &mut self,
        track: MixerTrackIndex,
        to: MixerTrackIndex,
        level: f32,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        let mut sends = self.sends_of(track)?;
        match sends.iter_mut().find(|send| send.to == to) {
            Some(send) => send.level = level,
            None => sends.push(MixerSend { to, level }),
        }
        self.apply_sends(track, sends, cx)
    }

    /// Removes the send from `track` into `to`. Does nothing if there is none.
    pub fn remove_mixer_send(
        &mut self,
        track: MixerTrackIndex,
        to: MixerTrackIndex,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        let mut sends = self.sends_of(track)?;
        let before = sends.len();
        sends.retain(|send| send.to != to);
        if sends.len() == before {
            return Ok(());
        }
        self.apply_sends(track, sends, cx)
    }

    fn sends_of(&self, track: MixerTrackIndex) -> Result<Vec<MixerSend>, StateError> {
        Ok(self
            .project
            .mixer_track(track)
            .ok_or(EditError::MixerTrackOutOfRange(track))?
            .sends
            .clone())
    }

    fn apply_sends(
        &mut self,
        index: MixerTrackIndex,
        sends: Vec<MixerSend>,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        self.apply(Edit::SetMixerSends { index, sends }, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::AppContext as _;
    use studio_core::{EditError, MixerTrackIndex};

    use crate::error::StateError;
    use crate::project_store::ProjectStore;

    #[gpui::test]
    fn sends_are_set_changed_removed_and_undone(cx: &mut gpui::TestAppContext) {
        let store = cx.new(ProjectStore::new);
        let (one, two) = (MixerTrackIndex(1), MixerTrackIndex(2));
        store.update(cx, |store, cx| {
            store.set_mixer_send(one, two, 0.5, cx).unwrap();
            store.set_mixer_send(one, two, 0.8, cx).unwrap();
            let sends = &store.project().mixer.tracks[1].sends;
            assert_eq!(sends.len(), 1);
            assert_eq!(sends[0].level, 0.8);

            let looped = store.set_mixer_send(two, one, 1.0, cx);
            assert!(matches!(
                looped,
                Err(StateError::Edit(EditError::MixerCycle(_)))
            ));

            store.remove_mixer_send(one, two, cx).unwrap();
            assert!(store.project().mixer.tracks[1].sends.is_empty());
            store.undo(cx);
            assert_eq!(store.project().mixer.tracks[1].sends[0].level, 0.8);
        });
    }
}
