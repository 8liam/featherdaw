//! Builds one undoable project edit when a recording ends.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use gpui::component::{WindowExt as _, notification::Notification};
use gpui::{Context, Window};
use studio_core::{
    AutomationTarget, Bpm, ChannelId, Clip, ClipSource, CurvePoint, Edit, EditLabel, EngineCommand,
    ExpressionKind, LoopRegion, MixerTrackIndex, Note, NoteCurves, NoteExpression, NoteId,
    NoteTake, PatternField, PatternId, PatternLane, PatternLength, PlayMode, PlaylistTrack,
    PlaylistTrackId, PrintCapture, Project, RecordingPosition, RenderAutomation,
    RenderAutomationTarget, SampleId, SamplePool, Snap, SnapRound, TakeGroup, TakeSource, Tick,
    TimeSignature, curve_from_samples, frames_per_tick, snap_tick, ticks_per_bar,
};
use studio_project::ProcessorSlots;
use studio_state::{AppState, ProjectStore, Punch};

use super::config::{
    AUTOMATION_SONG_ONLY, INPUT_LOST, NOTHING_CAPTURED, PRINT_NEEDS_MONITOR, PUNCH_SONG_ONLY,
};
use super::live_input::Source;
use super::types::Workspace;
use crate::audio::{
    self,
    input::{AudioTake, InputCapture},
};

pub(super) struct Take {
    pattern: PatternId,
    mode: PlayMode,
    pattern_length: Tick,
    snap: Snap,
    signature: TimeSignature,
    tempo: TempoMap,
    midi_clock: Option<(Tick, f64)>,
    position: Option<RecordingPosition>,
    notes_enabled: bool,
    held: HashMap<Source, (ChannelId, PendingNote)>,
    /// Recorded notes by loop pass and channel. The pass is always 0
    /// unless loop passes are kept as takes.
    notes: BTreeMap<(u64, ChannelId), Vec<Note>>,
    /// Keep each loop pass as its own take.
    loop_takes: bool,
    /// The song time selection song playback loops over while recording.
    /// `None` in pattern mode, where the pattern is the loop.
    song_loop: Option<LoopRegion>,
    /// Song time outside which nothing recorded is kept.
    punch: Option<LoopRegion>,
    input: Option<InputCapture>,
    /// The armed mixer track whose input is recorded; its channel feeds it.
    input_track: Option<MixerTrackIndex>,
    /// Where a printed take plays back: past the track whose effects it
    /// already holds, to that track's destination. `None` for a dry take.
    printed_to: Option<MixerTrackIndex>,
    /// Control moves are captured into automation.
    automation: bool,
}

struct PendingNote {
    pass: u64,
    start: Tick,
    elapsed: Tick,
    key: u8,
    velocity: f32,
    /// Expression played on the note so far, in time order, timed from
    /// `elapsed`.
    expression: Vec<(ExpressionKind, CurvePoint)>,
}

impl PendingNote {
    /// The played expression as curves of a note `length` ticks long.
    fn curves(&self, length: Tick) -> Option<Arc<NoteCurves>> {
        let mut curves = NoteCurves::default();
        for kind in ExpressionKind::ALL {
            let mut samples: Vec<CurvePoint> = self
                .expression
                .iter()
                .filter(|(played, _)| *played == kind)
                .map(|(_, point)| *point)
                .collect();
            // The note was neutral until the first value came.
            if samples.first().is_some_and(|first| first.at > Tick::ZERO) {
                let neutral = CurvePoint {
                    at: Tick::ZERO,
                    value: kind.neutral(),
                };
                samples.insert(0, neutral);
            }
            samples.retain(|point| point.at <= length);
            *curves.points_mut(kind) = curve_from_samples(kind, &samples);
        }
        curves.shared()
    }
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

    fn position_at(&mut self, received_at: Option<Instant>) -> Option<RecordingPosition> {
        let mut position = self.position?;
        let started_at = position.started_at?;
        if let Some(received_at) = received_at {
            // The first recording frame anchors the monotonic clock to the transport.
            let seconds = received_at
                .checked_duration_since(started_at)?
                .as_secs_f64();
            // Cache the last whole tick and its elapsed time so a long take
            // does not integrate from the beginning on every MIDI event.
            let (anchor, anchor_seconds) = self
                .midi_clock
                .filter(|&(_, anchor_seconds)| anchor_seconds <= seconds)
                .unwrap_or((position.origin, 0.0));
            let (ticks, remainder) = self.tempo.advance(anchor, seconds - anchor_seconds);
            let tick = anchor.saturating_add(ticks);
            self.midi_clock = Some((tick, seconds - remainder));
            position.elapsed = Tick(tick.0.saturating_sub(position.origin.0));
        }
        Some(position)
    }

    fn down(
        &mut self,
        source: Source,
        channel: ChannelId,
        key: u8,
        velocity: f32,
        received_at: Option<Instant>,
    ) {
        if !self.notes_enabled {
            return;
        }
        let Some(pos) = self.position_at(received_at) else {
            return;
        };
        let unwrapped = pos.origin.0.saturating_add(pos.elapsed.0);
        let (raw, pass) = match (self.mode, self.song_loop) {
            (PlayMode::Pattern, _) => (
                Tick(unwrapped % self.pattern_length.0),
                unwrapped / self.pattern_length.0,
            ),
            (PlayMode::Song, Some(region)) => {
                let (pass, at) = fold_song(Tick(unwrapped), region);
                (Tick(at.0.saturating_sub(self.anchor(pos).0)), pass)
            }
            (PlayMode::Song, None) => (pos.elapsed, 0),
        };
        let pass = if self.loop_takes { pass } else { 0 };
        let mut start = snap_tick(raw, self.snap, self.signature, SnapRound::Nearest);
        if self.mode == PlayMode::Pattern {
            start.0 %= self.pattern_length.0;
        }
        self.held.insert(
            source,
            (
                channel,
                PendingNote {
                    pass,
                    start,
                    elapsed: pos.elapsed,
                    key,
                    velocity,
                    expression: Vec::new(),
                },
            ),
        );
    }

    /// Adds an expression value to the held note `source`.
    fn express(
        &mut self,
        source: Source,
        kind: ExpressionKind,
        value: f32,
        received_at: Option<Instant>,
    ) {
        let Some(pos) = self.position_at(received_at) else {
            return;
        };
        if let Some((_, pending)) = self.held.get_mut(&source) {
            let at = pos.elapsed.saturating_sub(pending.elapsed);
            pending.expression.push((kind, CurvePoint { at, value }));
        }
    }

    fn up(&mut self, source: Source, received_at: Option<Instant>) {
        let Some((channel, pending)) = self.held.remove(&source) else {
            return;
        };
        let elapsed = self
            .position_at(received_at)
            .map_or(pending.elapsed, |pos| pos.elapsed);
        let mut length = elapsed.0.saturating_sub(pending.elapsed.0).max(1);
        if self.mode == PlayMode::Pattern {
            length = length.min(self.pattern_length.0 - pending.start.0);
        }
        let anchor = self.position.map_or(Tick::ZERO, |pos| self.anchor(pos));
        let at = anchor.saturating_add(pending.start);
        if let Some(region) = self.song_loop.filter(|_| self.mode == PlayMode::Song) {
            length = length.min(region.end.0.saturating_sub(at.0)).max(1);
        }
        if let Some(punch) = self.punch {
            if at < punch.start || at >= punch.end {
                return;
            }
            length = length.min(punch.end.0 - at.0);
        }
        self.notes
            .entry((pending.pass, channel))
            .or_default()
            .push(Note {
                id: NoteId(0),
                start: pending.start,
                length: Tick(length),
                key: pending.key,
                velocity: pending.velocity,
                pan: 0.0,
                muted: false,
                expr: NoteExpression {
                    curves: pending.curves(Tick(length)),
                    ..NoteExpression::default()
                },
            });
    }

    /// Song tick that recorded note starts count from: the record start,
    /// or the loop start when a looping song recording began before it.
    fn anchor(&self, position: RecordingPosition) -> Tick {
        match self.song_loop {
            Some(region) if self.mode == PlayMode::Song => position.origin.min(region.start),
            _ => position.origin,
        }
    }

    fn note_edits(mut self, store: &mut ProjectStore, edits: &mut Vec<Edit>) {
        let Some(pattern) = store.project().pattern(self.pattern) else {
            return;
        };
        let old_length = pattern.length_ticks(self.signature);
        let passes: BTreeSet<u64> = self.notes.keys().map(|(pass, _)| *pass).collect();
        let notes = std::mem::take(&mut self.notes);
        let mut end = Tick::ZERO;
        if passes.len() > 1 {
            end = notes
                .values()
                .flatten()
                .map(|note| note.start.saturating_add(note.length))
                .max()
                .unwrap_or(Tick::ZERO);
            take_note_edits(store, self.pattern, notes, edits);
            // Pattern takes play in the pattern; song takes still need a clip.
            if self.mode != PlayMode::Song {
                return;
            }
        } else {
            let mut merged: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
            for ((_, channel), notes) in notes {
                merged.entry(channel).or_default().extend(notes);
            }
            for (channel, mut notes) in merged {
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
        let Some(start) = self.position.map(|position| self.anchor(position)) else {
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

/// Edits that keep each loop pass's notes as a take. The last pass is
/// active: its notes are added to the pattern. Every take also holds the
/// notes the recorded channels had before recording.
fn take_note_edits(
    store: &mut ProjectStore,
    pattern: PatternId,
    notes: BTreeMap<(u64, ChannelId), Vec<Note>>,
    edits: &mut Vec<Edit>,
) {
    let project = store.project();
    let Some(existing) = project.pattern(pattern) else {
        return;
    };
    let mut passes: BTreeMap<u64, BTreeMap<ChannelId, Vec<Note>>> = BTreeMap::new();
    for ((pass, channel), notes) in notes {
        if project.channel_index(channel).is_some() {
            passes.entry(pass).or_default().insert(channel, notes);
        }
    }
    let channels: BTreeSet<ChannelId> = passes
        .values()
        .flat_map(|pass| pass.keys().copied())
        .collect();
    let before: BTreeMap<ChannelId, Vec<Note>> = channels
        .iter()
        .map(|&channel| {
            let notes = existing
                .lane(channel)
                .map(|lane| lane.notes.clone())
                .unwrap_or_default();
            (channel, notes)
        })
        .collect();
    let Some(last) = passes.keys().next_back().copied() else {
        return;
    };
    let mut takes = Vec::with_capacity(passes.len());
    for (pass, mut recorded) in passes {
        for notes in recorded.values_mut() {
            for note in notes.iter_mut() {
                note.id = store.allocate_note_id();
            }
        }
        if pass == last {
            for (&channel, notes) in &recorded {
                edits.push(Edit::AddNotes {
                    pattern,
                    channel,
                    notes: notes.clone(),
                });
            }
        }
        let lanes = channels
            .iter()
            .map(|&channel| {
                let mut notes = before[&channel].clone();
                notes.extend(recorded.remove(&channel).unwrap_or_default());
                notes.sort_by_key(|note| (note.start, note.id));
                PatternLane { channel, notes }
            })
            .filter(|lane| !lane.notes.is_empty())
            .collect();
        takes.push(NoteTake { lanes });
    }
    let active = (takes.len() - 1) as u32;
    let group = TakeGroup {
        id: store.allocate_take_group_id(),
        active,
        source: TakeSource::Notes { pattern, takes },
    };
    let index = store.project().takes.len();
    edits.push(Edit::AddTakeGroup { group, index });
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
    fn fixed(base: Bpm) -> Self {
        Self { base, lane: None }
    }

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

    /// Whole ticks traversed and seconds left in the next tick.
    fn advance(&self, start: Tick, mut seconds: f64) -> (Tick, f64) {
        let Some(lane) = &self.lane else {
            let tick_seconds = frames_per_tick(1, self.base);
            let ticks = seconds / tick_seconds;
            return (Tick(ticks as u64), ticks.fract() * tick_seconds);
        };
        let mut ticks = 0;
        loop {
            let midpoint = start.0.saturating_add(ticks) as f64 + 0.5;
            let bpm = lane.value_at(midpoint).map_or(self.base, Bpm);
            let tick_seconds = frames_per_tick(1, bpm);
            if seconds < tick_seconds {
                return (Tick(ticks), seconds);
            }
            seconds -= tick_seconds;
            ticks += 1;
        }
    }
}

/// Sends the channels the edits add to `track`, so recorded audio plays
/// through the armed track it came in on.
fn route_new_channels(edits: &mut [Edit], track: MixerTrackIndex) {
    for edit in edits {
        if let Edit::AddChannel { channel, .. } = edit {
            channel.mixer_track = track;
        }
    }
}

/// What a take needs to know about printing the armed track.
#[derive(Clone, Copy)]
struct Print {
    /// The track records wet.
    wet: bool,
    /// Its input plays through its effects now, which printing needs.
    monitoring: bool,
    /// Where its output goes.
    route_to: MixerTrackIndex,
}

/// One loop pass of a take: where it lands, how far into the recording
/// it starts, and how long it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LoopPass {
    pub(super) start: Tick,
    pub(super) offset: Tick,
    pub(super) length: Tick,
}

/// Splits a recording of `length` ticks that started at `origin` while
/// playback looped over `region` into passes. The first pass starts at the
/// origin, which may lie before the region (pre-roll), later ones at the
/// region start.
pub(super) fn loop_passes(origin: Tick, length: Tick, region: LoopRegion) -> Vec<LoopPass> {
    let mut passes = Vec::new();
    let loop_length = region.length().0;
    if loop_length == 0 {
        return passes;
    }
    let mut start = if origin < region.end {
        origin
    } else {
        Tick(region.start.0 + (origin.0 - region.start.0) % loop_length)
    };
    let mut offset = 0;
    while offset < length.0 {
        let span = (region.end.0 - start.0).min(length.0 - offset);
        passes.push(LoopPass {
            start,
            offset: Tick(offset),
            length: Tick(span),
        });
        offset += span;
        start = region.start;
    }
    passes
}

/// Where unwrapped song tick `at` of a recording looping over `region`
/// plays, and in which pass: 0 until the first jump back.
fn fold_song(at: Tick, region: LoopRegion) -> (u64, Tick) {
    let length = region.length().0;
    if at < region.end || length == 0 {
        return (0, at);
    }
    let past = at.0 - region.end.0;
    (past / length + 1, Tick(region.start.0 + past % length))
}

/// The passes cut to what falls inside `punch`; passes wholly outside it
/// are dropped.
pub(super) fn punch_passes(passes: Vec<LoopPass>, punch: Option<LoopRegion>) -> Vec<LoopPass> {
    let Some(punch) = punch else {
        return passes;
    };
    passes
        .into_iter()
        .filter_map(|pass| {
            let start = pass.start.max(punch.start);
            let end = pass.start.saturating_add(pass.length).min(punch.end);
            (start < end).then(|| LoopPass {
                start,
                offset: pass.offset.saturating_add(start.saturating_sub(pass.start)),
                length: end.saturating_sub(start),
            })
        })
        .collect()
}

/// How a take's audio becomes clips: the loop playback went round, and
/// the song range to keep.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AudioLayout {
    /// With a loop, a take that spans more than one pass becomes one clip
    /// per pass, each on its own track, grouped as takes with the last
    /// pass active.
    pub(super) loop_region: Option<LoopRegion>,
    /// Punch range: clips are cut to it.
    pub(super) punch: Option<LoopRegion>,
}

/// Adds the take's audio as playlist clips. Returns the new sample, or
/// `None` when nothing falls inside the punch range.
fn audio_edits(
    store: &mut ProjectStore,
    take: &AudioTake,
    start: Tick,
    tempo: &TempoMap,
    layout: AudioLayout,
    edits: &mut Vec<Edit>,
) -> Option<SampleId> {
    // The last frame already lies inside the clip, as with an imported loop.
    let seconds = take.frames.saturating_sub(1) as f64 / f64::from(take.sample_rate);
    let (ticks, remainder) = tempo.advance(start, seconds);
    let length = Tick(ticks.0.saturating_add(u64::from(remainder > 0.0)).max(1));
    let whole = LoopPass {
        start,
        offset: Tick::ZERO,
        length,
    };
    let passes = match layout.loop_region {
        Some(region) => loop_passes(start, length, region),
        None => vec![whole],
    };
    let passes = punch_passes(passes, layout.punch);
    let first = *passes.first()?;
    let frames_per_tick = frames_per_tick(take.sample_rate, tempo.base);
    let track = take_track(store, first.start, first.length, edits);
    let sample = store.allocate_sample_id();
    let mut audio_edits = store.audio_clip_edits(
        sample,
        &take.path,
        track,
        first.start,
        take.frames,
        take.sample_rate,
    );
    let mut template = None;
    for edit in &mut audio_edits {
        if let Edit::AddClips { clips } = edit {
            for clip in clips {
                clip.length = first.length;
                if let ClipSource::Audio { offset_frames, .. } = &mut clip.source {
                    *offset_frames = (first.offset.0 as f64 * frames_per_tick).round() as u64;
                }
                template = Some(*clip);
            }
        }
    }
    edits.extend(audio_edits);
    if passes.len() > 1
        && let Some(template) = template
    {
        take_clip_edits(
            store,
            template,
            &passes,
            tempo.base,
            take.sample_rate,
            edits,
        );
    }
    Some(sample)
}

/// Adds a clip for every pass after the first, mutes all but the last and
/// groups them as takes.
fn take_clip_edits(
    store: &mut ProjectStore,
    first: Clip,
    passes: &[LoopPass],
    tempo: Bpm,
    sample_rate: u32,
    edits: &mut Vec<Edit>,
) {
    let ClipSource::Audio { channel, audio, .. } = first.source else {
        return;
    };
    let frames_per_tick = frames_per_tick(sample_rate, tempo);
    let mut ids = vec![first.id];
    for pass in &passes[1..] {
        let track = take_track(store, pass.start, pass.length, edits);
        let clip = Clip {
            id: store.allocate_clip_id(),
            track,
            start: pass.start,
            length: pass.length,
            source: ClipSource::Audio {
                channel,
                offset_frames: (pass.offset.0 as f64 * frames_per_tick).round() as u64,
                audio,
            },
            muted: false,
        };
        ids.push(clip.id);
        edits.push(Edit::AddClips { clips: vec![clip] });
    }
    let last = ids[ids.len() - 1];
    for edit in edits.iter_mut() {
        if let Edit::AddClips { clips } = edit {
            for clip in clips.iter_mut().filter(|clip| ids.contains(&clip.id)) {
                clip.muted = clip.id != last;
            }
        }
    }
    let group = TakeGroup {
        id: store.allocate_take_group_id(),
        active: (ids.len() - 1) as u32,
        source: TakeSource::Audio { clips: ids },
    };
    let index = store.project().takes.len();
    edits.push(Edit::AddTakeGroup { group, index });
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
        let options = workspace.record_filter;
        let signature = project.time_signature;
        let tempo = if workspace.play_mode == PlayMode::Song && options.notes {
            TempoMap::from_project(project, app.engine.read(cx).processors().slots())
        } else {
            TempoMap::fixed(project.tempo)
        };
        let mut take = Take {
            pattern: workspace.current_pattern,
            mode: workspace.play_mode,
            signature,
            tempo,
            midi_clock: None,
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
            loop_takes: false,
            song_loop: None,
            punch: None,
            input: None,
            input_track: None,
            printed_to: None,
            automation: options.automation && workspace.play_mode == PlayMode::Song,
        };
        let song = workspace.play_mode == PlayMode::Song;
        let selection = project.playlist.loop_region;
        let playhead = app.engine.read(cx).state().playhead;
        // A song loops over the selection only from a playhead before its
        // end, as playback would jump back at once otherwise.
        take.song_loop =
            selection.filter(|region| song && options.loop_takes && playhead < region.end);
        take.loop_takes = options.loop_takes && (!song || take.song_loop.is_some());
        take.punch = options.punch.range(selection).filter(|_| song);
        let punch_song_only = options.punch != Punch::Off && !song;
        let song_only = options.automation && !song;
        let count_in_bars = if workspace.count_in {
            workspace.count_in_bars
        } else {
            0
        };
        let armed = project
            .mixer
            .tracks
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, track)| {
                let input = track.input.filter(|_| track.armed)?;
                let print = Print {
                    wet: track.record_wet,
                    monitoring: track.monitoring(),
                    route_to: track.route_to,
                };
                Some((MixerTrackIndex(u16::try_from(index).ok()?), input, print))
            });
        let input_pair = armed.map_or(0, |(_, pair, _)| pair);
        take.input_track = armed.map(|(track, _, _)| track);
        let print = armed.filter(|(_, _, print)| print.wet);
        let unmonitored = print.is_some_and(|(_, _, print)| !print.monitoring);
        let print = print.filter(|(_, _, print)| print.monitoring);
        let mut sink = None;
        take.input = if !options.audio {
            None
        } else if let Some((index, _, print)) = print {
            take.printed_to = Some(print.route_to);
            let rate = app.engine.read(cx).sample_rate();
            match InputCapture::print(rate, store.path()) {
                Ok((input, feeder)) => {
                    sink = Some(PrintCapture {
                        track: index.0,
                        sink: Box::new(feeder),
                    });
                    Some(input)
                }
                Err(error) => {
                    window.push_notification(
                        Notification::error(format!("Could not record audio. {error}")),
                        cx,
                    );
                    None
                }
            }
        } else {
            match InputCapture::start(&audio::settings(cx), store.path(), input_pair) {
                Ok(input) => Some(input),
                Err(error) => {
                    window.push_notification(
                        Notification::error(format!("Could not record audio. {error}")),
                        cx,
                    );
                    None
                }
            }
        };
        if !options.notes && take.input.is_none() && !take.automation {
            return;
        }

        if song_only {
            hint(AUTOMATION_SONG_ONLY, cx);
        }
        if punch_song_only {
            hint(PUNCH_SONG_ONLY, cx);
        }
        if unmonitored && options.audio {
            hint(PRINT_NEEDS_MONITOR, cx);
        }
        let printing = sink.is_some();
        if let Some(sink) = sink {
            self.send(EngineCommand::SetPrintCapture(Some(sink)), cx);
        }
        let bridge = AppState::global(cx).engine.clone();
        let automation = take.automation;
        let loop_song = take.song_loop.is_some();
        let started = bridge.update(cx, |bridge, cx| {
            let started = bridge.start_recording(count_in_bars, loop_song, cx);
            if started && automation {
                bridge.start_automation_capture();
            }
            started
        });
        if started {
            self.take = Some(take);
            hint(
                if count_in_bars > 0 {
                    "Recording armed with count-in"
                } else {
                    "Recording"
                },
                cx,
            );
        } else {
            if printing {
                self.send(EngineCommand::SetPrintCapture(None), cx);
            }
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
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        self.sync_take(cx);
        if let Some(take) = &mut self.take {
            take.down(source, channel, key, velocity, received_at);
        }
    }

    pub(super) fn record_expression(
        &mut self,
        source: Source,
        kind: ExpressionKind,
        value: f32,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        if self.take.is_none() {
            return;
        }
        self.sync_take(cx);
        if let Some(take) = &mut self.take {
            take.express(source, kind, value, received_at);
        }
    }

    pub(super) fn record_note_off(
        &mut self,
        source: Source,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        self.sync_take(cx);
        if let Some(take) = &mut self.take {
            take.up(source, received_at);
        }
    }

    pub(super) fn finish_take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_take(cx);
        let Some(mut take) = self.take.take() else {
            return;
        };
        self.send(EngineCommand::EndRecording, cx);
        if take.printed_to.is_some() {
            self.send(EngineCommand::SetPrintCapture(None), cx);
        }
        let captures = AppState::global(cx)
            .engine
            .clone()
            .update(cx, |bridge, _| bridge.finish_automation_capture());
        let sources: Vec<_> = take.held.keys().copied().collect();
        for source in sources {
            take.up(source, None);
        }
        if take.input.as_ref().is_some_and(InputCapture::lost) {
            window.push_notification(Notification::warning(INPUT_LOST), cx);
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
        let layout = AudioLayout {
            loop_region: match take.song_loop {
                Some(region) => Some(region),
                None => take
                    .loop_takes
                    .then(|| LoopRegion::between(Tick::ZERO, take.pattern_length))
                    .flatten(),
            },
            punch: take.punch,
        };
        // A printed take already holds the track's effects, so it plays
        // past them.
        let input_track = take.printed_to.or(take.input_track);
        let app = AppState::global(cx);
        let project = app.project.clone();
        let engine = app.engine.clone();
        let result = project.update(cx, |store, cx| {
            let mut edits = Vec::new();
            take.note_edits(store, &mut edits);
            let sample = audio.as_ref().and_then(|audio| {
                let tempo =
                    TempoMap::from_project(store.project(), engine.read(cx).processors().slots());
                let sample = audio_edits(store, audio, start, &tempo, layout, &mut edits);
                if sample.is_none() {
                    // Nothing fell inside the punch range.
                    let _ = std::fs::remove_file(&audio.path);
                }
                if let Some(track) = input_track {
                    route_new_channels(&mut edits, track);
                }
                sample
            });
            let automation =
                store.recorded_automation_edits(&captures, engine.read(cx).processors());
            edits.extend(automation);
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
            Ok((false, _)) => hint(NOTHING_CAPTURED, cx),
            Err(error) => window.push_notification(
                Notification::error(format!("Could not add recorded take. {error}")),
                cx,
            ),
        }
    }
}

#[cfg(test)]
mod tests;
