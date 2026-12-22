//! Applying edits and file operations.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{Context, EventEmitter};
use studio_core::{
    ChannelId, ChannelKind, ClipId, Edit, EditError, EditLabel, EffectSlotId, NoteId, PanelKind,
    PatternId, PlaylistTrackId, ProcessorKey, Project, SampleId, SampleRef,
};
use studio_project::{History, ProcessorHost, ProjectError};

use super::config::{REDO_HINT, UNDO_HINT};
use super::types::ProjectStore;

mod audio_clip;
mod automation;
mod automation_record;
mod controllers;
mod files;
mod mixer;
mod song;
use crate::error::StateError;
use crate::types::{ChangeScope, ProjectEvent};
pub use audio_clip::audio_length;
pub use automation::{automation_source, create_automation_clip, free_track};
pub use controllers::{
    ControlOutcome, FeedbackMemory, LinkFeedback, ScoreDumpError, accept_controller_learn,
    control_change, control_input, controller_feedback, dump_score_log, remove_controller_link,
    set_global_links, start_controller_learn, start_last_tweaked_learn, update_controller_learn,
};

type HistoryStep = fn(&mut History, &mut Project) -> Result<Option<EditLabel>, ProjectError>;

impl EventEmitter<ProjectEvent> for ProjectStore {}

impl ProjectStore {
    /// A store holding a new default project.
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let mut project = Project::new_default();
        project.meta.created_unix_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        Self {
            project,
            files: Default::default(),
            controller_burst: None,
            history: History::default(),
            dirty: false,
            path: None,
        }
    }

    /// Seeds a fresh project's empty drum channels with the installed starter kit.
    pub fn load_starter_kit(&mut self, cx: &mut Context<Self>) {
        if self.path.is_some() || self.dirty || !self.project.samples.is_empty() {
            return;
        }
        let Some(root) = studio_library::packs::root() else {
            return;
        };
        for (name, file) in [
            ("Kick", "Drums/Kicks/Kick - Deep.wav"),
            ("Clap", "Drums/Claps/Clap - Room.wav"),
            ("Hat", "Drums/Hats/Hat - Closed Tight.wav"),
            ("Snare", "Drums/Snares/Snare - Dry.wav"),
        ] {
            let path = root.join(file);
            let channel = self
                .project
                .channels
                .iter()
                .enumerate()
                .find_map(|(index, channel)| match channel.kind {
                    ChannelKind::Sampler {
                        sample: None,
                        root_key,
                    } if channel.name == name => Some((index, root_key)),
                    _ => None,
                });
            let Some((index, root_key)) = channel.filter(|_| path.is_file()) else {
                continue;
            };
            let id = self.project.allocate_sample_id();
            self.project.channels[index].kind = ChannelKind::Sampler {
                sample: Some(id),
                root_key,
            };
            self.project.samples.push(SampleRef {
                id,
                path,
                relative_path: None,
            });
        }
        if !self.project.samples.is_empty() {
            cx.emit(ProjectEvent::Loaded);
            cx.notify();
        }
    }

    /// The open project.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Folder for audio rendered from the project, next to its file. `None`
    /// until the project is saved.
    pub fn rendered_dir(&self) -> Option<std::path::PathBuf> {
        let folder = self.path()?.parent()?;
        Some(folder.join(studio_core::RENDERED_DIR))
    }

    /// Applies an edit, records its inverse and announces the change.
    pub fn apply(&mut self, edit: Edit, cx: &mut Context<Self>) -> Result<(), StateError> {
        let label = edit.label();
        let scope = change_scope(&edit);
        let inverse = studio_core::apply(&mut self.project, edit)?;
        self.history.record(label, inverse);
        self.controller_burst = None;
        self.changed(scope, cx);
        Ok(())
    }

    /// Plans edits with `plan`, which may only allocate ids from the
    /// project's counter. On error the counter is restored. Apply the
    /// returned edits with `apply`.
    pub fn plan_with<T>(
        &mut self,
        plan: impl FnOnce(&mut Project) -> Result<T, EditError>,
    ) -> Result<T, StateError> {
        let ids = self.project.id_counter();
        plan(&mut self.project).map_err(|error| {
            self.project.restore_id_counter(ids);
            error.into()
        })
    }

    /// Runs `change` on the project for callers that build and apply edits
    /// themselves, such as the control socket. When `change` returns an
    /// inverse, it is recorded as one undo step and the change is announced
    /// like `apply`. On error the project must be unchanged.
    pub fn apply_with<T, E>(
        &mut self,
        change: impl FnOnce(&mut Project) -> Result<(T, Option<(EditLabel, Edit)>), E>,
        cx: &mut Context<Self>,
    ) -> Result<T, E> {
        let ids = self.project.id_counter();
        let (value, undo) = change(&mut self.project).inspect_err(|_| {
            self.project.restore_id_counter(ids);
        })?;
        if let Some((label, inverse)) = undo {
            let scope = change_scope(&inverse);
            self.history.record(label, inverse);
            self.controller_burst = None;
            self.changed(scope, cx);
        }
        Ok(value)
    }

    /// Undoes one step.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.step_history(History::undo, UNDO_HINT, cx);
    }

    /// Redoes one step.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.step_history(History::redo, REDO_HINT, cx);
    }

    /// Undoes one step and returns its label, or `None` when there was none.
    pub fn undo_labelled(&mut self, cx: &mut Context<Self>) -> Option<String> {
        self.step_history(History::undo, UNDO_HINT, cx)
    }

    /// Redoes one step and returns its label, or `None` when there was none.
    pub fn redo_labelled(&mut self, cx: &mut Context<Self>) -> Option<String> {
        self.step_history(History::redo, REDO_HINT, cx)
    }

    /// FL's Cmd+Z toggle.
    pub fn undo_toggle(&mut self, cx: &mut Context<Self>) {
        let hint = if self.history.toggle_will_redo() {
            REDO_HINT
        } else {
            UNDO_HINT
        };
        self.step_history(History::undo_toggle, hint, cx);
    }

    /// Whether there are unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// File the project was loaded from or saved to.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Forgets the file, so Save asks for a new one. For projects that ship
    /// inside the installation and must not be overwritten.
    pub fn forget_path(&mut self, cx: &mut Context<Self>) {
        self.path = None;
        cx.notify();
    }

    /// Records which panels are open, just before a save. This is view state:
    /// it adds no undo step and does not mark the project dirty.
    pub fn sync_panel_visibility(&mut self, visible: impl Fn(PanelKind) -> bool) {
        for panel in &mut self.project.panels.panels {
            panel.visible = visible(panel.kind);
        }
    }

    /// Copies hosted plugins' own data into the project, just before a save.
    /// Like panel visibility, it adds no undo step.
    pub fn sync_processor_blobs(&mut self, host: &mut ProcessorHost) {
        host.capture_blobs(&mut self.project);
    }

    /// Number of edits available to undo.
    pub fn history_len(&self) -> usize {
        self.history.undo_len()
    }

    /// Maximum supported mixer fader gain.
    pub const MIXER_VOLUME_MAX: f32 = studio_project::config::MIXER_VOLUME_MAX;

    /// A new id for any project item. Use it before building an `Add` edit.
    pub fn allocate_id(&mut self) -> u64 {
        self.project.allocate_id()
    }

    /// A new channel id.
    pub fn allocate_channel_id(&mut self) -> ChannelId {
        self.project.allocate_channel_id()
    }

    /// A new pattern id.
    pub fn allocate_pattern_id(&mut self) -> PatternId {
        self.project.allocate_pattern_id()
    }

    /// A new playlist track id.
    pub fn allocate_playlist_track_id(&mut self) -> PlaylistTrackId {
        self.project.allocate_playlist_track_id()
    }

    /// A new clip id.
    pub fn allocate_clip_id(&mut self) -> ClipId {
        self.project.allocate_clip_id()
    }

    /// A new note id.
    pub fn allocate_note_id(&mut self) -> NoteId {
        self.project.allocate_note_id()
    }

    /// A new effect slot id.
    pub fn allocate_effect_slot_id(&mut self) -> EffectSlotId {
        self.project.allocate_effect_slot_id()
    }

    /// A new automation id.
    pub fn allocate_automation_id(&mut self) -> studio_core::AutomationId {
        self.project.allocate_automation_id()
    }

    /// A new internal controller id.
    pub fn allocate_controller_id(&mut self) -> studio_core::ControllerId {
        self.project.allocate_controller_id()
    }

    /// A new take group id.
    pub fn allocate_take_group_id(&mut self) -> studio_core::TakeGroupId {
        self.project.allocate_take_group_id()
    }

    /// A new sample id.
    pub fn allocate_sample_id(&mut self) -> SampleId {
        self.project.allocate_sample_id()
    }

    fn changed(&mut self, scope: ChangeScope, cx: &mut Context<Self>) {
        self.files.revision += 1;
        self.dirty = true;
        cx.emit(ProjectEvent::Changed(scope));
        cx.notify();
    }

    fn step_history(
        &mut self,
        step: HistoryStep,
        hint: &str,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        self.controller_burst = None;
        match step(&mut self.history, &mut self.project) {
            Ok(Some(label)) => {
                files::set_hint(format!("{hint} {}", label.0), cx);
                self.changed(ChangeScope::All, cx);
                // Back at the saved depth, nothing is unsaved.
                self.dirty = !self.history.is_clean();
                Some(label.0.into_owned())
            }
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(%error, "history step failed");
                None
            }
        }
    }
}

/// The narrowest scope that covers everything `edit` touches.
pub(crate) fn change_scope(edit: &Edit) -> ChangeScope {
    match edit {
        Edit::AddChannel { .. } | Edit::MoveChannel { .. } | Edit::SetChannel { .. } => {
            ChangeScope::Channels
        }
        Edit::AddPattern { .. } | Edit::MovePattern { .. } | Edit::SetPattern { .. } => {
            ChangeScope::Patterns
        }
        Edit::AddNotes { pattern, .. }
        | Edit::RemoveNotes { pattern, .. }
        | Edit::ReplaceNotes { pattern, .. } => ChangeScope::Pattern(*pattern),
        Edit::AddPlaylistTrack { .. }
        | Edit::RemovePlaylistTrack { .. }
        | Edit::SetPlaylistTrack { .. }
        | Edit::AddClips { .. }
        | Edit::RemoveClips { .. }
        | Edit::ReplaceClips { .. }
        | Edit::AddMarker { .. }
        | Edit::RemoveMarker { .. }
        | Edit::SetMarker { .. }
        | Edit::SetLoopRegion { .. }
        | Edit::SetLaunchSlot { .. }
        | Edit::SetPerformance { .. }
        | Edit::AddAutomation { .. }
        | Edit::RemoveAutomation { .. }
        | Edit::SetAutomation { .. } => ChangeScope::Playlist,
        Edit::SetMixerTrack { .. }
        | Edit::SetMixerSends { .. }
        | Edit::AddEffect { .. }
        | Edit::RemoveEffect { .. }
        | Edit::MoveEffect { .. }
        | Edit::SetEffect { .. }
        | Edit::AddController { .. }
        | Edit::RemoveController { .. }
        | Edit::SetController { .. } => ChangeScope::Mixer,
        Edit::SetProcessorParam { target, .. }
        | Edit::SetProcessor { target, .. }
        | Edit::SetProcessorSandbox { target, .. } => match target {
            ProcessorKey::Channel(_) | ProcessorKey::ChannelNode { .. } => ChangeScope::Channels,
            ProcessorKey::Effect(_) | ProcessorKey::EffectNode { .. } => ChangeScope::Mixer,
        },
        Edit::SetTempo { .. } | Edit::SetTimeSignature { .. } => ChangeScope::Tempo,
        Edit::SetSwing { .. } => ChangeScope::Patterns,
        Edit::AddSample { .. } | Edit::RemoveSample { .. } => ChangeScope::Samples,
        Edit::SetProjectInfo { .. }
        | Edit::SetControllerLinks { .. }
        | Edit::SetMpe { .. }
        | Edit::SetPitchEdit { .. }
        | Edit::AddTakeGroup { .. }
        | Edit::RemoveTakeGroup { .. } => ChangeScope::Info,
        // Removals cascade into notes and clips.
        Edit::RemoveChannel { .. } | Edit::RemovePattern { .. } | Edit::SetPanelLayout { .. } => {
            ChangeScope::All
        }
        // Swaps notes in a pattern or mutes clips.
        Edit::SelectTake { .. } => ChangeScope::All,
        Edit::Batch { edits, .. } => {
            let mut scopes = edits.iter().map(change_scope);
            let first = scopes.next().unwrap_or(ChangeScope::All);
            if scopes.all(|scope| scope == first) {
                first
            } else {
                ChangeScope::All
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use studio_core::Bpm;

    use super::*;

    fn batch(edits: Vec<Edit>) -> Edit {
        Edit::Batch {
            label: EditLabel(Cow::Borrowed("Test")),
            edits,
        }
    }

    #[test]
    fn batch_scope_is_the_shared_scope_or_all() {
        let tempo = || Edit::SetTempo { tempo: Bpm(90.0) };
        let clips = || Edit::RemoveClips { ids: Vec::new() };
        assert_eq!(
            change_scope(&batch(vec![tempo(), tempo()])),
            ChangeScope::Tempo
        );
        assert_eq!(
            change_scope(&batch(vec![tempo(), clips()])),
            ChangeScope::All
        );
        assert_eq!(change_scope(&batch(Vec::new())), ChangeScope::All);
    }

    #[gpui::test]
    fn apply_marks_dirty_and_rejects_bad_edits(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;

        let store = cx.new(ProjectStore::new);
        store.update(cx, |store, cx| {
            assert!(!store.is_dirty());
            let missing = Edit::RemoveChannel { id: ChannelId(999) };
            assert!(store.apply(missing, cx).is_err());
            assert!(!store.is_dirty());
            store
                .apply(Edit::SetTempo { tempo: Bpm(100.0) }, cx)
                .unwrap();
            assert!(store.is_dirty());
            assert_eq!(store.project().tempo, Bpm(100.0));
        });
    }

    #[gpui::test]
    fn undoing_every_step_clears_dirty(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;

        let store = cx.new(ProjectStore::new);
        store.update(cx, |store, cx| {
            store
                .apply(Edit::SetTempo { tempo: Bpm(100.0) }, cx)
                .unwrap();
            store
                .apply(Edit::SetTempo { tempo: Bpm(110.0) }, cx)
                .unwrap();
            store.undo(cx);
            assert!(store.is_dirty());
            store.undo(cx);
            assert_eq!(store.history_len(), 0);
            assert!(!store.is_dirty());
            store.redo(cx);
            assert!(store.is_dirty());
        });
    }

    #[gpui::test]
    fn refused_apply_with_restores_the_id_counter(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;

        let store = cx.new(ProjectStore::new);
        store.update(cx, |store, cx| {
            let ids = store.project().id_counter();
            let refused = store.apply_with(
                |project| {
                    project.allocate_id();
                    Err::<((), Option<(EditLabel, Edit)>), ()>(())
                },
                cx,
            );
            assert!(refused.is_err());
            assert_eq!(store.project().id_counter(), ids);
        });
    }
}
