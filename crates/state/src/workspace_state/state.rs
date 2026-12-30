//! Setters.

use gpui::{Context, Entity, EventEmitter, SharedString};
use smallvec::smallvec;
use studio_core::{ChannelId, PanelKind, PatternId, PlayMode, ProcessorKey, Project, Snap, Tick};

use super::config::INITIAL_METRONOME;
use super::types::{ChannelSelection, GhostNotes, PitchSource, WorkspaceEvent, WorkspaceState};
use crate::project_store::ProjectStore;
use crate::steps::{PatternEditTarget, PatternEditor, pattern_editor_in};
use crate::types::{ChangeScope, EditTool, PanelVisibility, ProjectEvent};

impl WorkspaceState {
    /// Starts on the first pattern with the first channel selected.
    pub fn new(project: &Entity<ProjectStore>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(project, |this, project, event, cx| {
            let project = project.read(cx).project();
            match event {
                ProjectEvent::Loaded => {
                    this.current_pattern = pattern_or_first(project, PatternId::default());
                    this.selected_channels = project
                        .channels
                        .iter()
                        .take(1)
                        .map(|channel| channel.id)
                        .collect();
                    this.panels = panel_visibility(project);
                }
                ProjectEvent::Changed(
                    ChangeScope::Channels | ChangeScope::All | ChangeScope::Patterns,
                ) => {
                    let current = pattern_or_first(project, this.current_pattern);
                    let previous_count = this.selected_channels.len();
                    this.selected_channels
                        .retain(|id| project.channel(*id).is_some());
                    if current == this.current_pattern
                        && previous_count == this.selected_channels.len()
                    {
                        return;
                    }
                    this.current_pattern = current;
                }
                _ => return,
            }
            cx.notify();
        })
        .detach();
        let model = project.read(cx).project();
        Self {
            project: project.clone(),
            metronome: INITIAL_METRONOME,
            record_armed: false,
            record_filter: Default::default(),
            count_in: false,
            count_in_bars: super::config::DEFAULT_COUNT_IN_BARS,
            current_pattern: pattern_or_first(model, PatternId::default()),
            selected_channels: model
                .channels
                .iter()
                .take(1)
                .map(|channel| channel.id)
                .collect(),
            play_mode: PlayMode::default(),
            snap: Snap::default(),
            tool: EditTool::default(),
            typing_piano: false,
            edit_patterns_in: PatternEditTarget::default(),
            scroll_to_position: true,
            ghost_notes: GhostNotes::default(),
            hint: SharedString::default(),
            panels: panel_visibility(model),
            controller_learn: studio_core::LearnState::Idle,
            link_motions: Vec::new(),
            link_feedback: Vec::new(),
            global_links: Vec::new(),
            launch_learn: None,
            score_log: Default::default(),
            audio_editor_file: None,
            audio_editor_target: None,
            audio_editor_request: 0,
            pitch_editor_source: None,
            pitch_editor_request: 0,
        }
    }

    /// Shows another pattern.
    pub fn set_current_pattern(&mut self, pattern: PatternId, cx: &mut Context<Self>) {
        self.current_pattern = pattern_or_first(self.project.read(cx).project(), pattern);
        cx.notify();
    }

    /// Selects the following pattern, wrapping at the end.
    pub fn next_pattern(&mut self, cx: &mut Context<Self>) {
        self.step_pattern(1, cx);
    }

    /// Selects the previous pattern, wrapping at the beginning.
    pub fn prev_pattern(&mut self, cx: &mut Context<Self>) {
        self.step_pattern(-1, cx);
    }

    fn step_pattern(&mut self, delta: isize, cx: &mut Context<Self>) {
        let project = self.project.read(cx).project();
        if !project.patterns.is_empty() {
            let index = project.pattern_index(self.current_pattern).unwrap_or(0) as isize;
            let next = (index + delta).rem_euclid(project.patterns.len() as isize) as usize;
            self.current_pattern = project.patterns[next].id;
            cx.notify();
        }
    }

    /// Replaces the channel selection.
    pub fn set_selected_channels(&mut self, channels: ChannelSelection, cx: &mut Context<Self>) {
        self.selected_channels = channels;
        cx.notify();
    }

    /// Switches between pattern and song playback.
    pub fn set_play_mode(&mut self, mode: PlayMode, cx: &mut Context<Self>) {
        self.play_mode = mode;
        cx.notify();
    }

    /// Updates the displayed metronome state.
    pub fn set_metronome(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.metronome = enabled;
        cx.notify();
    }

    /// Changes the grid.
    pub fn set_snap(&mut self, snap: Snap, cx: &mut Context<Self>) {
        self.snap = snap;
        cx.notify();
    }

    /// Changes the editing tool.
    pub fn set_tool(&mut self, tool: EditTool, cx: &mut Context<Self>) {
        self.tool = tool;
        cx.notify();
    }

    /// Sets where double-clicked pattern clips open.
    pub fn set_edit_patterns_in(&mut self, target: PatternEditTarget, cx: &mut Context<Self>) {
        self.edit_patterns_in = target;
        cx.notify();
    }

    /// Shows or hides ghost notes, and with `hidden` replaces the channels
    /// left out of them.
    pub fn set_ghost_notes(
        &mut self,
        show: Option<bool>,
        hidden: Option<std::collections::BTreeSet<ChannelId>>,
        cx: &mut Context<Self>,
    ) {
        let ghosts = &mut self.ghost_notes;
        if let Some(show) = show {
            ghosts.show = show;
        }
        if let Some(hidden) = hidden {
            ghosts.hidden = hidden;
        }
        ghosts.revision = ghosts.revision.wrapping_add(1);
        cx.notify();
    }

    /// Shows or hides one channel's ghost notes.
    pub fn toggle_ghost_channel(&mut self, channel: ChannelId, cx: &mut Context<Self>) {
        let mut hidden = self.ghost_notes.hidden.clone();
        if !hidden.remove(&channel) {
            hidden.insert(channel);
        }
        self.set_ghost_notes(None, Some(hidden), cx);
    }

    /// Turns "Scroll to position" on or off.
    pub fn set_scroll_to_position(&mut self, on: bool, cx: &mut Context<Self>) {
        self.scroll_to_position = on;
        cx.notify();
    }

    /// Turns the typing keyboard piano on or off.
    pub fn set_typing_piano(&mut self, on: bool, cx: &mut Context<Self>) {
        self.typing_piano = on;
        cx.notify();
    }

    /// Shows a message in the hint bar.
    pub fn set_hint(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.hint = text.into();
        cx.notify();
    }

    /// Opens or closes a panel.
    pub fn set_panel_visible(&mut self, kind: PanelKind, visible: bool, cx: &mut Context<Self>) {
        self.panels.set_visible(kind, visible);
        cx.notify();
    }

    /// Opens a panel and asks the workspace to bring it to the front with
    /// the focus. Unlike a toggle, an open panel stays open.
    pub fn show_panel(&mut self, kind: PanelKind, cx: &mut Context<Self>) {
        self.set_panel_visible(kind, true, cx);
        cx.emit(WorkspaceEvent::PanelShown(kind));
    }

    /// Opens `path` in the audio editor and shows the editor in front.
    /// `target` is the clip or channel that plays the file, if any.
    pub fn open_audio_editor(
        &mut self,
        path: std::path::PathBuf,
        target: Option<studio_core::SampleTarget>,
        cx: &mut Context<Self>,
    ) {
        self.audio_editor_file = Some(path);
        self.audio_editor_target = target;
        self.audio_editor_request += 1;
        self.show_panel(PanelKind::AudioEditor, cx);
    }

    /// Opens `source` in the pitch editor and shows the editor in front.
    pub fn open_pitch_editor(&mut self, source: PitchSource, cx: &mut Context<Self>) {
        self.pitch_editor_source = Some(source);
        self.pitch_editor_request += 1;
        self.show_panel(PanelKind::PitchEditor, cx);
    }

    /// Closes a panel and asks the workspace to move the focus on.
    pub fn hide_panel(&mut self, kind: PanelKind, cx: &mut Context<Self>) {
        self.set_panel_visible(kind, false, cx);
        cx.emit(WorkspaceEvent::PanelHidden(kind));
    }

    /// Selects `channel` alone, the piano roll's target.
    pub fn select_channel(&mut self, channel: ChannelId, cx: &mut Context<Self>) {
        self.set_selected_channels(smallvec![channel], cx);
    }

    /// Shows `channel`'s notes in the piano roll, in `pattern` or the
    /// current pattern.
    pub fn open_piano_roll(
        &mut self,
        pattern: Option<PatternId>,
        channel: ChannelId,
        cx: &mut Context<Self>,
    ) {
        if let Some(pattern) = pattern {
            self.set_current_pattern(pattern, cx);
        }
        self.select_channel(channel, cx);
        self.show_panel(PanelKind::PianoRoll, cx);
    }

    /// Opens the piano roll on `channel` scrolled to pattern tick `at`,
    /// centering `key`, or the channel's note nearest `at` when `key` is
    /// `None`.
    pub fn open_piano_roll_at(
        &mut self,
        pattern: Option<PatternId>,
        channel: ChannelId,
        at: Tick,
        key: Option<u8>,
        cx: &mut Context<Self>,
    ) {
        self.open_piano_roll(pattern, channel, cx);
        let key = key.or_else(|| {
            let project = self.project.read(cx).project();
            let notes = &project.pattern(self.current_pattern)?.lane(channel)?.notes;
            nearest_key(notes, at)
        });
        cx.emit(WorkspaceEvent::RevealPianoRoll { at, key });
    }

    /// Asks the workspace view to open `channel`'s settings, or its plugin
    /// editor for an instrument.
    pub fn open_channel_settings(&mut self, channel: ChannelId, cx: &mut Context<Self>) {
        self.select_channel(channel, cx);
        cx.emit(WorkspaceEvent::OpenChannelSettings(channel));
    }

    /// Asks the workspace view to open the editor of `key` under `title`.
    pub fn open_plugin_editor(
        &mut self,
        key: ProcessorKey,
        title: SharedString,
        cx: &mut Context<Self>,
    ) {
        cx.emit(WorkspaceEvent::OpenPluginEditor(key, title));
    }

    /// FL's mini piano roll click: hides the piano roll when it already
    /// shows `channel`, else opens it there.
    pub fn toggle_piano_roll(&mut self, channel: ChannelId, cx: &mut Context<Self>) {
        let showing = self.panels.is_visible(PanelKind::PianoRoll)
            && self.selected_channels.first() == Some(&channel);
        if showing {
            self.hide_panel(PanelKind::PianoRoll, cx);
        } else {
            self.open_piano_roll(None, channel, cx);
        }
    }

    /// Makes `pattern` current and opens it where FL Studio's automatic
    /// rule says, or in the other editor when `alternate`. Returns where it
    /// opened; `None` when the pattern does not exist or no channel can take
    /// the piano roll.
    pub fn edit_pattern(
        &mut self,
        pattern: PatternId,
        alternate: bool,
        cx: &mut Context<Self>,
    ) -> Option<PatternEditor> {
        self.edit_pattern_at(pattern, alternate, None, cx)
    }

    /// [`Self::edit_pattern`], scrolling the piano roll to pattern tick `at`
    /// when "Scroll to position" is on.
    pub fn edit_pattern_at(
        &mut self,
        pattern: PatternId,
        alternate: bool,
        at: Option<Tick>,
        cx: &mut Context<Self>,
    ) -> Option<PatternEditor> {
        let project = self.project.read(cx).project();
        let selected = self
            .selected_channels
            .first()
            .copied()
            .or_else(|| project.channels.first().map(|channel| channel.id));
        let editor = pattern_editor_in(
            project.pattern(pattern)?,
            selected,
            alternate,
            self.edit_patterns_in,
        )?;
        self.set_current_pattern(pattern, cx);
        match (editor, at.filter(|_| self.scroll_to_position)) {
            (PatternEditor::PianoRoll(channel), Some(at)) => {
                self.open_piano_roll_at(None, channel, at, None, cx)
            }
            (PatternEditor::PianoRoll(channel), None) => self.open_piano_roll(None, channel, cx),
            (PatternEditor::ChannelRack, _) => self.show_panel(PanelKind::ChannelRack, cx),
        }
        Some(editor)
    }
}

impl EventEmitter<WorkspaceEvent> for WorkspaceState {}

/// The key of the note sounding at `at`, else of the note starting closest to it.
pub(crate) fn nearest_key(notes: &[studio_core::Note], at: Tick) -> Option<u8> {
    let sounding = notes
        .iter()
        .find(|note| note.start <= at && at.0 < note.start.0.saturating_add(note.length.0));
    sounding
        .or_else(|| notes.iter().min_by_key(|note| note.start.0.abs_diff(at.0)))
        .map(|note| note.key)
}

fn pattern_or_first(project: &Project, requested: PatternId) -> PatternId {
    if project.pattern(requested).is_some() {
        requested
    } else {
        project
            .patterns
            .first()
            .map_or_else(PatternId::default, |pattern| pattern.id)
    }
}

fn panel_visibility(project: &Project) -> PanelVisibility {
    let mut panels = PanelVisibility::default();
    for panel in &project.panels.panels {
        panels.set_visible(panel.kind, panel.visible);
    }
    panels
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{AppContext as _, TestAppContext};
    use studio_core::{Edit, Note, Pattern, Tick};

    use super::*;

    #[gpui::test]
    fn selection_clamps_and_wraps_after_edits(cx: &mut TestAppContext) {
        let store = cx.new(ProjectStore::new);
        let workspace = cx.new(|cx| WorkspaceState::new(&store, cx));
        let (first, second) = store.update(cx, |store, cx| {
            let first = store.project().patterns[0].id;
            let second = store.allocate_pattern_id();
            store
                .apply(
                    Edit::AddPattern {
                        pattern: Pattern::numbered(second, 2),
                        index: 1,
                    },
                    cx,
                )
                .unwrap();
            (first, second)
        });
        workspace.update(cx, |workspace, cx| {
            workspace.set_current_pattern(PatternId(u32::MAX), cx);
            assert_eq!(workspace.current_pattern, first);
            workspace.prev_pattern(cx);
            assert_eq!(workspace.current_pattern, second);
            workspace.next_pattern(cx);
            assert_eq!(workspace.current_pattern, first);
            workspace.set_current_pattern(second, cx);
        });
        store.update(cx, |store, cx| {
            store.apply(Edit::RemovePattern { id: second }, cx).unwrap()
        });
        workspace.update(cx, |workspace, _| {
            assert_eq!(workspace.current_pattern, first)
        });
    }

    #[gpui::test]
    fn edit_pattern_follows_the_automatic_rule(cx: &mut TestAppContext) {
        let store = cx.new(ProjectStore::new);
        let workspace = cx.new(|cx| WorkspaceState::new(&store, cx));
        let shown = Rc::new(RefCell::new(Vec::new()));
        let seen = Rc::clone(&shown);
        cx.update(|cx| {
            cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
                seen.borrow_mut().push(event.clone())
            })
            .detach()
        });
        let (pattern, second) = store.update(cx, |store, cx| {
            let project = store.project();
            let (pattern, second) = (project.patterns[0].id, project.channels[1].id);
            let note = Note {
                id: store.allocate_note_id(),
                start: Tick::ZERO,
                length: Tick(studio_core::time::ticks_per_step().0 * 3),
                key: 60,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            };
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel: second,
                        notes: vec![note],
                    },
                    cx,
                )
                .unwrap();
            (pattern, second)
        });
        workspace.update(cx, |workspace, cx| {
            assert_eq!(
                workspace.edit_pattern(pattern, false, cx),
                Some(PatternEditor::PianoRoll(second))
            );
            assert_eq!(workspace.current_pattern, pattern);
            assert_eq!(workspace.selected_channels.as_slice(), &[second]);
            assert!(workspace.panels.is_visible(PanelKind::PianoRoll));
            assert_eq!(
                workspace.edit_pattern(pattern, true, cx),
                Some(PatternEditor::ChannelRack)
            );
            assert!(workspace.panels.is_visible(PanelKind::ChannelRack));
            assert_eq!(workspace.edit_pattern(PatternId(u32::MAX), false, cx), None);
        });
        assert_eq!(
            shown.borrow().as_slice(),
            &[
                WorkspaceEvent::PanelShown(PanelKind::PianoRoll),
                WorkspaceEvent::PanelShown(PanelKind::ChannelRack),
            ]
        );

        // "Scroll to position" reveals the clicked time and the note there.
        shown.borrow_mut().clear();
        let at = Tick(studio_core::time::ticks_per_step().0);
        workspace.update(cx, |workspace, cx| {
            workspace.edit_pattern_at(pattern, false, Some(at), cx);
            workspace.set_scroll_to_position(false, cx);
            workspace.edit_pattern_at(pattern, false, Some(at), cx);
            workspace.open_piano_roll_at(None, second, Tick(500), Some(72), cx);
        });
        assert_eq!(
            shown.borrow().as_slice(),
            &[
                WorkspaceEvent::PanelShown(PanelKind::PianoRoll),
                WorkspaceEvent::RevealPianoRoll { at, key: Some(60) },
                WorkspaceEvent::PanelShown(PanelKind::PianoRoll),
                WorkspaceEvent::PanelShown(PanelKind::PianoRoll),
                WorkspaceEvent::RevealPianoRoll {
                    at: Tick(500),
                    key: Some(72)
                },
            ]
        );
    }

    #[test]
    fn nearest_key_prefers_the_sounding_note() {
        let note = |start: u64, length: u64, key: u8| Note {
            id: studio_core::NoteId(u64::from(key)),
            start: Tick(start),
            length: Tick(length),
            key,
            velocity: 1.0,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        };
        let notes = [note(0, 96, 60), note(48, 10, 64), note(400, 24, 67)];
        assert_eq!(super::nearest_key(&notes, Tick(50)), Some(60));
        assert_eq!(super::nearest_key(&notes, Tick(300)), Some(67));
        assert_eq!(super::nearest_key(&[], Tick(0)), None);
    }
}
