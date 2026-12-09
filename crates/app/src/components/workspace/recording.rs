//! Builds one undoable project edit when a recording ends.

use std::collections::{BTreeMap, HashMap};

use gpui::component::{WindowExt as _, notification::Notification};
use gpui::{Context, Window};
use studio_core::{
    AutomationTarget, Bpm, ChannelId, Clip, ClipSource, Edit, EditLabel, EngineCommand, Note,
    NoteId, PatternField, PatternId, PatternLength, PlayMode, PlaylistTrack, PlaylistTrackId,
    Project, RecordingPosition, RenderAutomation, RenderAutomationTarget, SampleId, SamplePool,
    Snap, SnapRound, Tick, TimeSignature, frames_per_tick, snap_tick, ticks_per_bar,
};
use studio_project::ProcessorSlots;
use studio_state::{AppState, ProjectStore};

use super::live_input::Source;
use super::types::Workspace;
use crate::audio::{
    self,
    input::{AudioTake, InputCapture},
};

#[derive(Clone, Copy)]
pub(super) struct RecordingOptions {
    pub(super) notes: bool,
    pub(super) audio: bool,
    pub(super) quantize: bool,
}

impl Default for RecordingOptions {
    fn default() -> Self {
        Self {
            notes: true,
            audio: false,
            quantize: false,
        }
    }
}

pub(super) struct Take {
    pattern: PatternId,
    mode: PlayMode,
    pattern_length: Tick,
    snap: Snap,
    signature: TimeSignature,
    position: Option<RecordingPosition>,
    notes_enabled: bool,
    held: HashMap<Source, (ChannelId, PendingNote)>,
    notes: BTreeMap<ChannelId, Vec<Note>>,
    input: Option<InputCapture>,
}

#[derive(Clone, Copy)]
struct PendingNote {
    start: Tick,
    elapsed: Tick,
    key: u8,
    velocity: f32,
}

impl Take {
    pub(super) fn matches(&self, pattern: PatternId, mode: PlayMode) -> bool {
        self.pattern == pattern && self.mode == mode
    }

    fn sync(&mut self, position: RecordingPosition) {
        self.position = Some(position);
        if let (Some(input), Some(started_at)) = (&self.input, position.started_at) {
            input.mark_start(started_at);
        }
    }

    fn down(&mut self, source: Source, channel: ChannelId, key: u8, velocity: f32) {
        if !self.notes_enabled {
            return;
        }
        let Some(pos) = self.position.filter(|pos| pos.started_at.is_some()) else {
            return;
        };
        let raw = match self.mode {
            PlayMode::Pattern => {
                Tick(pos.origin.0.saturating_add(pos.elapsed.0) % self.pattern_length.0)
            }
            PlayMode::Song => pos.elapsed,
        };
        let mut start = snap_tick(raw, self.snap, self.signature, SnapRound::Nearest);
        if self.mode == PlayMode::Pattern {
            start.0 %= self.pattern_length.0;
        }
        self.held.insert(
            source,
            (
                channel,
                PendingNote {
                    start,
                    elapsed: pos.elapsed,
                    key,
                    velocity,
                },
            ),
        );
    }

    fn up(&mut self, source: Source) {
        let Some((channel, pending)) = self.held.remove(&source) else {
            return;
        };
        let elapsed = self.position.map_or(pending.elapsed, |pos| pos.elapsed);
        let mut length = elapsed.0.saturating_sub(pending.elapsed.0).max(1);
        if self.mode == PlayMode::Pattern {
            length = length.min(self.pattern_length.0 - pending.start.0);
        }
        self.notes.entry(channel).or_default().push(Note {
            id: NoteId(0),
            start: pending.start,
            length: Tick(length),
            key: pending.key,
            velocity: pending.velocity,
            pan: 0.0,
            muted: false,
        });
    }

    fn note_edits(self, store: &mut ProjectStore, edits: &mut Vec<Edit>) {
        let Some(pattern) = store.project().pattern(self.pattern) else {
            return;
        };
        let old_length = pattern.length_ticks(self.signature);
        let mut end = Tick::ZERO;
        for (channel, mut notes) in self.notes {
            if store.project().channel_index(channel).is_none() {
                continue;
            }
            for note in &mut notes {
                note.id = store.allocate_note_id();
                end = end.max(note.start.saturating_add(note.length));
            }
            edits.push(Edit::AddNotes {
                pattern: self.pattern,
                channel,
                notes,
            });
        }
        let mut length = old_length;
        if self.mode == PlayMode::Song && end > old_length {
            let bar = ticks_per_bar(self.signature).0;
            length = Tick(end.0.div_ceil(bar).saturating_mul(bar));
            edits.push(Edit::SetPattern {
                id: self.pattern,
                field: PatternField::Length(PatternLength::Auto),
            });
        }
        if self.mode != PlayMode::Song || end == Tick::ZERO {
            return;
        }
        let Some(start) = self.position.map(|position| position.origin) else {
            return;
        };
        let source = ClipSource::Pattern {
            pattern: self.pattern,
            offset: Tick::ZERO,
        };
        if let Some(clip) = store
            .project()
            .playlist
            .clips
            .iter()
            .find(|clip| clip.start == start && clip.source == source)
        {
            if clip.length < end {
                edits.push(Edit::ReplaceClips {
                    clips: vec![Clip {
                        length: clip.length.max(length),
                        ..*clip
                    }],
                });
            }
        } else {
            let track = take_track(store, start, length, edits);
            let clip = Clip {
                id: store.allocate_clip_id(),
                track,
                start,
                length,
                source,
                muted: false,
            };
            edits.push(Edit::AddClips { clips: vec![clip] });
        }
    }
}

fn take_track(
    store: &mut ProjectStore,
    start: Tick,
    length: Tick,
    edits: &mut Vec<Edit>,
) -> PlaylistTrackId {
    let playlist = &store.project().playlist;
    let occupied = |track| {
        let overlaps = |clip: &Clip| {
            clip.track == track
                && clip.start < start.saturating_add(length)
                && start < clip.start.saturating_add(clip.length)
        };
        playlist.clips.iter().any(overlaps)
            || edits.iter().any(|edit| match edit {
                Edit::AddClips { clips } | Edit::ReplaceClips { clips } => {
                    clips.iter().any(overlaps)
                }
                _ => false,
            })
    };
    if let Some(track) = playlist
        .tracks
        .iter()
        .find(|track| !track.muted && !occupied(track.id))
    {
        return track.id;
    }
    let index = playlist.tracks.len()
        + edits
            .iter()
            .filter(|edit| matches!(edit, Edit::AddPlaylistTrack { .. }))
            .count();
    let id = store.allocate_playlist_track_id();
    edits.push(Edit::AddPlaylistTrack {
        track: PlaylistTrack::numbered(id, index + 1),
        index,
    });
    id
}

struct TempoMap {
    base: Bpm,
    lane: Option<RenderAutomation>,
}

impl TempoMap {
    fn from_project(project: &Project, slots: &ProcessorSlots) -> Self {
        let lane = if project
            .automation
            .iter()
            .any(|envelope| envelope.target == AutomationTarget::Tempo)
        {
            studio_project::compile_song(project, &SamplePool::new(), slots)
                .automation
                .into_iter()
                .find(|lane| lane.target == RenderAutomationTarget::Tempo)
        } else {
            None
        };
        Self {
            base: project.tempo,
            lane,
        }
    }

    fn ticks_for_seconds(&self, start: Tick, mut seconds: f64) -> f64 {
        let Some(lane) = &self.lane else {
            return seconds / frames_per_tick(1, self.base);
        };
        let mut ticks = 0;
        loop {
            let midpoint = start.0.saturating_add(ticks) as f64 + 0.5;
            let bpm = lane.value_at(midpoint).map_or(self.base, Bpm);
            let tick_seconds = frames_per_tick(1, bpm);
            if seconds < tick_seconds {
                return ticks as f64 + seconds / tick_seconds;
            }
            seconds -= tick_seconds;
            ticks += 1;
        }
    }
}

fn audio_edits(
    store: &mut ProjectStore,
    take: &AudioTake,
    start: Tick,
    tempo: &TempoMap,
    edits: &mut Vec<Edit>,
) -> SampleId {
    // The last frame already lies inside the clip, as with an imported loop.
    let seconds = take.frames.saturating_sub(1) as f64 / f64::from(take.sample_rate);
    let length = Tick((tempo.ticks_for_seconds(start, seconds).ceil() as u64).max(1));
    let track = take_track(store, start, length, edits);
    let sample = store.allocate_sample_id();
    let mut audio_edits = store.audio_clip_edits(
        sample,
        &take.path,
        track,
        start,
        take.frames,
        take.sample_rate,
    );
    for edit in &mut audio_edits {
        if let Edit::AddClips { clips } = edit {
            for clip in clips {
                clip.length = length;
            }
        }
    }
    edits.extend(audio_edits);
    sample
}

fn hint(message: impl Into<gpui::SharedString>, cx: &mut Context<Workspace>) {
    let message = message.into();
    AppState::global(cx)
        .workspace
        .clone()
        .update(cx, |workspace, cx| workspace.set_hint(message, cx));
}

impl Workspace {
    pub(super) fn toggle_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let armed = !AppState::global(cx).workspace.read(cx).record_armed;
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |workspace, cx| {
                workspace.record_armed = armed;
                cx.notify();
            });
        if !armed {
            self.finish_take(window, cx);
        } else if AppState::global(cx).engine.read(cx).state().playing {
            self.begin_take(window, cx);
        }
    }

    pub(super) fn begin_take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.take.is_some() {
            return;
        }
        let app = AppState::global(cx);
        let workspace = app.workspace.read(cx);
        let store = app.project.read(cx);
        let project = store.project();
        let options = self.recording_options;
        let signature = project.time_signature;
        let mut take = Take {
            pattern: workspace.current_pattern,
            mode: workspace.play_mode,
            signature,
            pattern_length: project
                .pattern(workspace.current_pattern)
                .map_or(ticks_per_bar(signature), |pattern| {
                    pattern.length_ticks(signature)
                }),
            snap: if options.quantize {
                workspace.snap
            } else {
                Snap::None
            },
            position: None,
            notes_enabled: options.notes,
            held: HashMap::new(),
            notes: BTreeMap::new(),
            input: None,
        };
        let count_in = workspace.count_in;
        take.input = if options.audio {
            match InputCapture::start(&audio::settings(cx), store.path()) {
                Ok(input) => Some(input),
                Err(error) => {
                    window.push_notification(
                        Notification::error(format!("Could not record audio. {error}")),
                        cx,
                    );
                    None
                }
            }
        } else {
            None
        };
        if !options.notes && take.input.is_none() {
            return;
        }

        let bridge = AppState::global(cx).engine.clone();
        if bridge.update(cx, |bridge, cx| bridge.start_recording(count_in, cx)) {
            self.take = Some(take);
            hint(
                if count_in {
                    "Recording armed with count-in"
                } else {
                    "Recording"
                },
                cx,
            );
        } else {
            if let Some(input) = take.input.take() {
                let _ = input.finish();
            }
            hint("Audio engine could not start recording", cx);
        }
    }

    pub(super) fn sync_take(&mut self, cx: &mut Context<Self>) {
        if let Some(take) = &mut self.take
            && let Some(position) = AppState::global(cx)
                .engine
                .clone()
                .update(cx, |bridge, _| bridge.recording_position())
        {
            take.sync(position);
        }
    }

    pub(super) fn record_note_on(
        &mut self,
        source: Source,
        channel: ChannelId,
        key: u8,
        velocity: f32,
        cx: &mut Context<Self>,
    ) {
        self.sync_take(cx);
        if let Some(take) = &mut self.take {
            take.down(source, channel, key, velocity);
        }
    }

    pub(super) fn record_note_off(&mut self, source: Source, cx: &mut Context<Self>) {
        self.sync_take(cx);
        if let Some(take) = &mut self.take {
            take.up(source);
        }
    }

    pub(super) fn finish_take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_take(cx);
        let Some(mut take) = self.take.take() else {
            return;
        };
        self.send(EngineCommand::EndRecording, cx);
        let sources: Vec<_> = take.held.keys().copied().collect();
        for source in sources {
            take.up(source);
        }
        let audio = take.input.take().and_then(|input| match input.finish() {
            Ok(take) => take,
            Err(error) => {
                window.push_notification(
                    Notification::error(format!("Could not save audio take. {error}")),
                    cx,
                );
                None
            }
        });
        let start = take.position.map_or(Tick::ZERO, |position| position.origin);
        let app = AppState::global(cx);
        let project = app.project.clone();
        let engine = app.engine.clone();
        let result = project.update(cx, |store, cx| {
            let mut edits = Vec::new();
            take.note_edits(store, &mut edits);
            let sample = audio.as_ref().map(|audio| {
                let tempo =
                    TempoMap::from_project(store.project(), engine.read(cx).processors().slots());
                audio_edits(store, audio, start, &tempo, &mut edits)
            });
            if edits.is_empty() {
                return Ok((false, None));
            }
            store.apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )?;
            let recorded_sample = sample.and_then(|id| store.project().sample(id).cloned());
            Ok::<_, studio_state::StateError>((true, recorded_sample))
        });
        match result {
            Ok((true, sample)) => {
                if let Some(sample) = sample {
                    AppState::global(cx)
                        .samples
                        .clone()
                        .update(cx, |samples, cx| samples.load_project_sample(sample, cx));
                }
                hint("Recorded take", cx);
            }
            Ok((false, _)) => hint("No notes or audio captured", cx),
            Err(error) => window.push_notification(
                Notification::error(format!("Could not add recorded take. {error}")),
                cx,
            ),
        }
    }
}

#[cfg(test)]
mod tests;
