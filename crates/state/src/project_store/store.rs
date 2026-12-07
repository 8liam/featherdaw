//! Applying edits and file operations.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{Context, EventEmitter, Task};
use studio_core::{
    ChannelId, ClipId, Edit, EditLabel, NoteId, PatternId, PlaylistTrackId, Project, SampleId,
};
use studio_project::{History, ProjectError};

use super::types::ProjectStore;
use crate::error::StateError;
use crate::types::{ChangeScope, ProjectEvent};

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
            history: History::default(),
            dirty: false,
            path: None,
        }
    }

    /// The open project.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Applies an edit, records its inverse and announces the change.
    pub fn apply(&mut self, edit: Edit, cx: &mut Context<Self>) -> Result<(), StateError> {
        let label = edit.label();
        let scope = change_scope(&edit);
        let inverse = studio_core::apply(&mut self.project, edit)?;
        self.history.record(label, inverse);
        self.dirty = true;
        cx.emit(ProjectEvent::Changed(scope));
        cx.notify();
        Ok(())
    }

    /// Undoes one step.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.step_history(History::undo, cx);
    }

    /// Redoes one step.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.step_history(History::redo, cx);
    }

    /// FL's Cmd+Z toggle.
    pub fn undo_toggle(&mut self, cx: &mut Context<Self>) {
        self.step_history(History::undo_toggle, cx);
    }

    /// Whether there are unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// File the project was loaded from or saved to.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Saves to `path`, or to the current file when `None`.
    pub fn save(
        &mut self,
        _path: Option<PathBuf>,
        _cx: &mut Context<Self>,
    ) -> Task<Result<(), StateError>> {
        // STUB(D): save on the background executor and emit Saved.
        Task::ready(Err(StateError::NotImplemented))
    }

    /// Replaces the project with the one at `path`.
    pub fn open(
        &mut self,
        _path: PathBuf,
        _cx: &mut Context<Self>,
    ) -> Task<Result<(), StateError>> {
        // STUB(D): load on the background executor and emit Loaded.
        Task::ready(Err(StateError::NotImplemented))
    }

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

    /// A new sample id.
    pub fn allocate_sample_id(&mut self) -> SampleId {
        self.project.allocate_sample_id()
    }

    fn step_history(&mut self, step: HistoryStep, cx: &mut Context<Self>) {
        match step(&mut self.history, &mut self.project) {
            Ok(Some(_label)) => {
                // STUB(D): show the label in the hint bar.
                self.dirty = true;
                cx.emit(ProjectEvent::Changed(ChangeScope::All));
                cx.notify();
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "history step failed"),
        }
    }
}

/// The narrowest scope that covers everything `edit` touches.
pub(crate) fn change_scope(edit: &Edit) -> ChangeScope {
    match edit {
        Edit::AddChannel { .. } | Edit::MoveChannel { .. } | Edit::SetChannel { .. } => {
            ChangeScope::Channels
        }
        Edit::AddPattern { .. } | Edit::SetPattern { .. } => ChangeScope::Patterns,
        Edit::AddNotes { pattern, .. }
        | Edit::RemoveNotes { pattern, .. }
        | Edit::ReplaceNotes { pattern, .. } => ChangeScope::Pattern(*pattern),
        Edit::AddPlaylistTrack { .. }
        | Edit::RemovePlaylistTrack { .. }
        | Edit::SetPlaylistTrack { .. }
        | Edit::AddClips { .. }
        | Edit::RemoveClips { .. }
        | Edit::ReplaceClips { .. } => ChangeScope::Playlist,
        Edit::SetMixerTrack { .. } => ChangeScope::Mixer,
        Edit::SetTempo { .. } | Edit::SetTimeSignature { .. } => ChangeScope::Tempo,
        Edit::AddSample { .. } | Edit::RemoveSample { .. } => ChangeScope::Samples,
        // Removals cascade into notes and clips.
        Edit::RemoveChannel { .. } | Edit::RemovePattern { .. } | Edit::SetPanelLayout { .. } => {
            ChangeScope::All
        }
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
}
