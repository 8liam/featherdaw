//! A seeded random source and a generator of edits for the current project.
//!
//! Most edits refer to things that exist, so they apply; some refer to ids
//! that do not, so the error paths run too. Ids come from the project's
//! counter, as the editor's own edits get them.

use std::borrow::Cow;

use studio_core::{
    Automation, AutomationField, AutomationPoint, AutomationTarget, ChannelAutomation,
    ChannelField, ChannelIcon, ChannelId, ChannelKind, Clip, ClipId, ClipSource, ClipStretch,
    Controller, ControllerField, ControllerId, ControllerKind, ControllerLink, CurveShape, Edit,
    EditLabel, EffectField, EffectSlot, EffectSlotId, EnvelopeSettings, FadeCurve, FormulaSettings,
    KeyboardSettings, LinkAction, LinkSource, LinkTarget, LoopRegion, MarkerField, MarkerId,
    MixerAutomation, MixerSend, MixerTrackField, MixerTrackIndex, MonitorMode, Note, NoteId,
    NoteTake, PanelGeometry, PanelKind, PanelLayout, Pattern, PatternField, PatternId, PatternLane,
    PatternLength, PitchEdit, PitchNote, PitchSettings, PitchSheet, PlaylistTrack,
    PlaylistTrackField, PlaylistTrackId, ProcessorKey, Project, ProjectInfo, Rgb, SampleId,
    SampleRef, TakeGroup, TakeGroupId, TakeSource, TargetLink, Tick, TimeMarker, TimeSignature,
    TrackHeight, TrackMode, TransportControl, XySettings,
};
use studio_core::{Bpm, Channel, Glide, MarkerAction, NoteColor, NoteExpression};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

/// Number of edit kinds `edit` picks from.
const EDIT_KINDS: u64 = 59;
/// Out of 100, how often an edit names an id that does not exist.
const MISSING_ID_PERCENT: u64 = 4;
/// Largest number of edits in a generated batch.
const BATCH_MAX: u64 = 4;
/// Ids far above anything the counter hands out.
const MISSING_ID_BASE: u64 = 1 << 30;
/// Song positions stay below this many ticks.
const TICK_SPAN: u64 = 7_680;
/// Folder under the temp dir for sample paths that never exist.
const MISSING_SAMPLE_DIR: &str = "featherdaw-fuzz-missing";
/// Processor kinds the generator uses. None needs a plugin to compile.
const PROCESSORS: [&str; 3] = ["studio.synth", "studio.eq", "studio.delay"];

/// SplitMix64: small, fast and the same on every machine.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value below `bound`, which must not be zero.
    pub(super) fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    pub(super) fn index(&mut self, len: usize) -> usize {
        self.below(len.max(1) as u64) as usize
    }

    pub(super) fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn flip(&mut self) -> bool {
        self.chance(50)
    }

    /// A value from `min` to `max` on a grid of a thousand steps, so files
    /// write it exactly.
    fn unit(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.below(1001) as f32 / 1000.0
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        (!items.is_empty()).then(|| &items[self.index(items.len())])
    }

    fn tick(&mut self) -> Tick {
        Tick(self.below(TICK_SPAN / 24) * 24)
    }

    fn name(&mut self) -> String {
        format!("n{}", self.below(1000))
    }

    fn color(&mut self) -> Rgb {
        Rgb(self.below(0x0100_0000) as u32)
    }
}

/// Builds one edit for `project`. It may allocate ids from the counter.
pub(super) fn edit(rng: &mut Rng, project: &mut Project) -> Edit {
    if rng.chance(6) {
        let count = 2 + rng.below(BATCH_MAX - 1);
        // Later edits of a batch see the project as it is before the batch,
        // so some of them fail and roll the batch back.
        let edits = (0..count).map(|_| single(rng, project)).collect();
        return Edit::Batch {
            label: EditLabel(Cow::Borrowed("fuzz batch")),
            edits,
        };
    }
    single(rng, project)
}

fn single(rng: &mut Rng, project: &mut Project) -> Edit {
    let mut g = Gen { rng, project };
    match g.rng.below(EDIT_KINDS) {
        0..=2 => g.add_channel(),
        3 => Edit::RemoveChannel { id: g.channel() },
        4 => Edit::MoveChannel {
            id: g.channel(),
            to: g.position(g.project.channels.len()),
        },
        5..=6 => g.set_channel(),
        7 => g.add_pattern(),
        8 => Edit::RemovePattern { id: g.pattern() },
        9 => Edit::MovePattern {
            id: g.pattern(),
            to: g.position(g.project.patterns.len()),
        },
        10 => g.set_pattern(),
        11..=14 => g.add_notes(),
        15 => g.remove_notes(),
        16..=17 => g.replace_notes(),
        18 => g.add_track(),
        19 => Edit::RemovePlaylistTrack { id: g.track() },
        20 => g.set_track(),
        21..=23 => g.add_clips(),
        24 => g.remove_clips(),
        25..=26 => g.replace_clips(),
        27 => g.add_marker(),
        28 => Edit::RemoveMarker { id: g.marker() },
        29 => g.set_marker(),
        30 => g.loop_region(),
        31..=32 => g.add_automation(),
        33 => Edit::RemoveAutomation { id: g.automation() },
        34..=35 => g.set_automation(),
        36 => g.add_take_group(),
        37 => Edit::RemoveTakeGroup { id: g.take_group() },
        38..=39 => g.select_take(),
        40 => g.set_mixer_track(),
        41 => g.set_sends(),
        42 => g.add_controller(),
        43 => Edit::RemoveController { id: g.controller() },
        44 => g.set_controller(),
        45 => g.add_effect(),
        46 => Edit::RemoveEffect { id: g.effect() },
        47 => Edit::MoveEffect {
            id: g.effect(),
            to: g.rng.index(3),
        },
        48 => g.set_effect(),
        49 => g.set_param(),
        50 => g.set_processor(),
        51 => g.settings(),
        52 => g.set_links(),
        53 => g.add_sample(),
        54 => Edit::RemoveSample { id: g.sample() },
        55 => g.panel_layout(),
        56 => Edit::SetProjectInfo {
            author: g.rng.name(),
            info: ProjectInfo {
                title: g.rng.name(),
                genre: String::new(),
                text: g.rng.name(),
            },
        },
        57 => g.pitch_edit(),
        _ => Edit::SetSwing {
            swing: g.rng.unit(0.0, studio_core::SWING_MAX),
        },
    }
}

struct Gen<'a> {
    rng: &'a mut Rng,
    project: &'a mut Project,
}

impl Gen<'_> {
    fn missing(&mut self) -> bool {
        self.rng.chance(MISSING_ID_PERCENT)
    }

    fn missing_id(&mut self) -> u64 {
        MISSING_ID_BASE + self.rng.below(1000)
    }

    /// An insert position, now and then one past the end.
    fn position(&mut self, len: usize) -> usize {
        if self.rng.chance(3) {
            return len + 1;
        }
        self.rng.index(len + 1)
    }

    fn channel(&mut self) -> ChannelId {
        let ids: Vec<_> = self.project.channels.iter().map(|c| c.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => ChannelId(self.missing_id() as u32),
        }
    }

    fn pattern(&mut self) -> PatternId {
        let ids: Vec<_> = self.project.patterns.iter().map(|p| p.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => PatternId(self.missing_id() as u32),
        }
    }

    fn track(&mut self) -> PlaylistTrackId {
        let ids: Vec<_> = self.project.playlist.tracks.iter().map(|t| t.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => PlaylistTrackId(self.missing_id() as u32),
        }
    }

    fn marker(&mut self) -> MarkerId {
        let ids: Vec<_> = self.project.playlist.markers.iter().map(|m| m.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => MarkerId(self.missing_id()),
        }
    }

    fn automation(&mut self) -> studio_core::AutomationId {
        let ids: Vec<_> = self.project.automation.iter().map(|a| a.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => studio_core::AutomationId(self.missing_id() as u32),
        }
    }

    fn take_group(&mut self) -> TakeGroupId {
        let ids: Vec<_> = self.project.takes.iter().map(|t| t.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => TakeGroupId(self.missing_id() as u32),
        }
    }

    fn controller(&mut self) -> ControllerId {
        let ids: Vec<_> = self.project.controllers.iter().map(|c| c.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => ControllerId(self.missing_id() as u32),
        }
    }

    fn effect_ids(&self) -> Vec<EffectSlotId> {
        let tracks = &self.project.mixer.tracks;
        tracks
            .iter()
            .flat_map(|track| track.effects.iter().map(|slot| slot.id))
            .collect()
    }

    fn effect(&mut self) -> EffectSlotId {
        let ids = self.effect_ids();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => EffectSlotId(self.missing_id()),
        }
    }

    fn sample(&mut self) -> SampleId {
        let ids: Vec<_> = self.project.samples.iter().map(|s| s.id).collect();
        match self.rng.pick(&ids) {
            Some(id) if !self.missing() => *id,
            _ => SampleId(self.missing_id()),
        }
    }

    fn clip_ids(&self) -> Vec<ClipId> {
        self.project.playlist.clips.iter().map(|c| c.id).collect()
    }

    fn mixer_track(&mut self) -> MixerTrackIndex {
        let count = self.project.mixer.tracks.len();
        let extra = usize::from(self.rng.chance(2));
        MixerTrackIndex((self.rng.index(count) + extra * count) as u16)
    }

    fn processor(&mut self) -> ProcessorConfig {
        let id = PROCESSORS[self.rng.index(PROCESSORS.len())];
        let mut config = ProcessorConfig::new(ProcessorId::new(id));
        for _ in 0..self.rng.below(3) {
            config.state.set_param(
                ParamId(self.rng.below(8) as u32),
                Some(self.rng.below(100) as f64 / 100.0),
            );
        }
        config
    }

    fn processor_key(&mut self) -> ProcessorKey {
        let instruments: Vec<_> = self
            .project
            .channels
            .iter()
            .filter(|c| matches!(c.kind, ChannelKind::Instrument { .. }))
            .map(|c| c.id)
            .collect();
        if self.rng.flip()
            && let Some(id) = self.rng.pick(&instruments)
        {
            return ProcessorKey::Channel(*id);
        }
        if self.rng.chance(10) {
            return ProcessorKey::Channel(self.channel());
        }
        ProcessorKey::Effect(self.effect())
    }

    fn channel_kind(&mut self) -> ChannelKind {
        match self.rng.below(5) {
            0 => {
                let samples: Vec<_> = self.project.samples.iter().map(|s| s.id).collect();
                ChannelKind::Sampler {
                    sample: self.rng.pick(&samples).copied(),
                    root_key: self.rng.below(128) as u8,
                }
            }
            1 => ChannelKind::AudioClip {
                sample: self.sample(),
            },
            2 => ChannelKind::Instrument {
                processor: self.processor(),
            },
            3 => {
                let children = (0..self.rng.below(3)).map(|_| self.channel()).collect();
                ChannelKind::Layer { children }
            }
            _ => ChannelKind::Sampler {
                sample: None,
                root_key: 60,
            },
        }
    }

    fn add_channel(&mut self) -> Edit {
        let id = self.project.allocate_channel_id();
        let mut channel = Channel::sampler(id, self.rng.name());
        channel.kind = self.channel_kind();
        channel.mixer_track = self.mixer_track();
        channel.volume = self.rng.unit(0.0, studio_core::CHANNEL_VOLUME_MAX);
        Edit::AddChannel {
            channel,
            index: self.position(self.project.channels.len()),
        }
    }

    fn set_channel(&mut self) -> Edit {
        let field = match self.rng.below(12) {
            0 => ChannelField::Name(self.rng.name()),
            1 => ChannelField::Color(self.rng.color()),
            2 => ChannelField::Volume(self.rng.unit(0.0, studio_core::CHANNEL_VOLUME_MAX)),
            3 => ChannelField::Pan(self.rng.unit(-1.0, 1.0)),
            4 => ChannelField::Muted(self.rng.flip()),
            5 => ChannelField::MixerTrack(self.mixer_track()),
            6 => ChannelField::Kind(self.channel_kind()),
            7 => {
                let tracks = self.project.mixer.tracks.len();
                let voice = studio_core::ChannelVoice {
                    mono: self.rng.flip(),
                    cut: self.rng.below(4) as u8,
                    note_target: self
                        .rng
                        .flip()
                        .then(|| MixerTrackIndex(self.rng.index(tracks) as u16)),
                    ..Default::default()
                };
                ChannelField::Voice(voice)
            }
            8 => ChannelField::Icon(self.rng.pick(&ChannelIcon::ALL).copied()),
            9 => ChannelField::LoopSteps(self.rng.flip().then(|| 1 + self.rng.below(32) as u32)),
            10 => ChannelField::Group(self.rng.flip().then(|| self.rng.name())),
            _ => ChannelField::MuteLocked(self.rng.flip()),
        };
        Edit::SetChannel {
            id: self.channel(),
            field,
        }
    }

    fn curves(&mut self) -> Option<std::sync::Arc<studio_core::NoteCurves>> {
        let bend = (0..self.rng.below(4))
            .map(|index| studio_core::CurvePoint {
                at: Tick(index * 10),
                value: self.rng.unit(-48.0, 48.0),
            })
            .collect();
        studio_core::NoteCurves {
            bend,
            ..Default::default()
        }
        .shared()
    }

    fn note(&mut self) -> Note {
        let id = self.project.allocate_note_id();
        self.note_with_id(id)
    }

    fn note_with_id(&mut self, id: NoteId) -> Note {
        let glide = [Glide::Off, Glide::Slide, Glide::Portamento];
        let expr = if self.rng.chance(20) {
            NoteExpression {
                release: self.rng.unit(0.0, 1.0),
                mod_x: self.rng.unit(0.0, 1.0),
                mod_y: self.rng.unit(0.0, 1.0),
                glide: glide[self.rng.index(glide.len())],
                color: NoteColor::new(self.rng.below(16) as u8),
                fine_pitch: self.rng.unit(-studio_core::NOTE_FINE_PITCH_MAX, 120.0),
                group: None,
                accent: self.rng.flip(),
                curves: self.curves(),
            }
        } else {
            NoteExpression::default()
        };
        Note {
            id,
            start: Tick(self.rng.below(64) * 24),
            length: Tick(24 * (1 + self.rng.below(8))),
            key: self.rng.below(128) as u8,
            velocity: self.rng.unit(0.0, 1.0),
            pan: self.rng.unit(-1.0, 1.0),
            muted: self.rng.chance(10),
            expr,
        }
    }

    fn notes(&mut self) -> Vec<Note> {
        (0..1 + self.rng.below(4)).map(|_| self.note()).collect()
    }

    fn add_pattern(&mut self) -> Edit {
        let id = self.project.allocate_pattern_id();
        let mut pattern = Pattern::numbered(id, self.project.patterns.len() + 1);
        if self.rng.flip() {
            pattern.length = PatternLength::Steps(16 * (1 + self.rng.below(4) as u32));
        }
        for _ in 0..self.rng.below(3) {
            // New patterns are copies, so their lanes are of channels that exist.
            let channel = self.channel();
            if self.project.channel(channel).is_none()
                || pattern.lanes.iter().any(|lane| lane.channel == channel)
            {
                continue;
            }
            let notes = self.notes();
            pattern.lanes.push(PatternLane { channel, notes });
        }
        Edit::AddPattern {
            pattern,
            index: self.position(self.project.patterns.len()),
        }
    }

    fn set_pattern(&mut self) -> Edit {
        let field = match self.rng.below(3) {
            0 => PatternField::Name(self.rng.name()),
            1 => PatternField::Color(self.rng.color()),
            _ if self.rng.flip() => PatternField::Length(PatternLength::Auto),
            _ => PatternField::Length(PatternLength::Steps(1 + self.rng.below(64) as u32)),
        };
        Edit::SetPattern {
            id: self.pattern(),
            field,
        }
    }

    /// A pattern and channel, preferring a lane that has notes.
    fn lane(&mut self) -> (PatternId, ChannelId, Vec<Note>) {
        let lanes: Vec<_> = self
            .project
            .patterns
            .iter()
            .flat_map(|p| {
                p.lanes
                    .iter()
                    .map(move |l| (p.id, l.channel, l.notes.clone()))
            })
            .collect();
        if self.rng.chance(80)
            && let Some(lane) = self.rng.pick(&lanes)
        {
            return lane.clone();
        }
        (self.pattern(), self.channel(), Vec::new())
    }

    fn add_notes(&mut self) -> Edit {
        let (pattern, channel, existing) = self.lane();
        let mut notes = self.notes();
        if self.rng.chance(3)
            && let Some(note) = self.rng.pick(&existing)
        {
            // An id the lane already has.
            notes.push(note.clone());
        }
        Edit::AddNotes {
            pattern,
            channel,
            notes,
        }
    }

    fn remove_notes(&mut self) -> Edit {
        let (pattern, channel, existing) = self.lane();
        let mut ids: Vec<_> = existing
            .iter()
            .filter(|_| self.rng.flip())
            .map(|note| note.id)
            .collect();
        if self.missing() {
            ids.push(NoteId(self.missing_id()));
        }
        Edit::RemoveNotes {
            pattern,
            channel,
            ids,
        }
    }

    fn replace_notes(&mut self) -> Edit {
        let (pattern, channel, existing) = self.lane();
        let mut notes = Vec::new();
        for note in &existing {
            if self.rng.flip() {
                notes.push(self.note_with_id(note.id));
            }
        }
        if self.missing() {
            let id = NoteId(self.missing_id());
            notes.push(self.note_with_id(id));
        }
        Edit::ReplaceNotes {
            pattern,
            channel,
            notes,
        }
    }

    fn add_track(&mut self) -> Edit {
        let id = self.project.allocate_playlist_track_id();
        let mut track = PlaylistTrack::numbered(id, self.project.playlist.tracks.len() + 1);
        track.grouped = self.rng.chance(20);
        Edit::AddPlaylistTrack {
            track,
            index: self.position(self.project.playlist.tracks.len()),
        }
    }

    fn set_track(&mut self) -> Edit {
        let heights = [TrackHeight::Small, TrackHeight::Normal, TrackHeight::Large];
        let modes = [TrackMode::Normal, TrackMode::Audio, TrackMode::Instrument];
        let field = match self.rng.below(8) {
            0 => PlaylistTrackField::Name(self.rng.name()),
            1 => PlaylistTrackField::Color(self.rng.color()),
            2 => PlaylistTrackField::Muted(self.rng.flip()),
            3 => PlaylistTrackField::Height(heights[self.rng.index(3)]),
            4 => PlaylistTrackField::Mode(modes[self.rng.index(3)]),
            5 => PlaylistTrackField::MuteLocked(self.rng.flip()),
            6 => PlaylistTrackField::Icon(self.rng.pick(&ChannelIcon::ALL).copied()),
            _ => PlaylistTrackField::Grouped(self.rng.flip()),
        };
        Edit::SetPlaylistTrack {
            id: self.track(),
            field,
        }
    }

    fn clip_source(&mut self) -> ClipSource {
        match self.rng.below(3) {
            0 => ClipSource::Pattern {
                pattern: self.pattern(),
                offset: Tick(self.rng.below(4) * 96),
            },
            1 => {
                let audio: Vec<_> = self
                    .project
                    .channels
                    .iter()
                    .filter(|c| matches!(c.kind, ChannelKind::AudioClip { .. }))
                    .map(|c| c.id)
                    .collect();
                let channel = match self.rng.pick(&audio) {
                    Some(id) if !self.missing() => *id,
                    _ => self.channel(),
                };
                let curves = [
                    FadeCurve::Linear,
                    FadeCurve::EqualPower,
                    FadeCurve::Exponential,
                ];
                let mut audio = studio_core::AudioClipParams::default();
                if self.rng.flip() {
                    audio.fade_in = Tick(self.rng.below(4) * 24);
                    audio.fade_out = Tick(self.rng.below(4) * 24);
                    audio.fade_in_curve = curves[self.rng.index(3)];
                    audio.pitch_cents = self.rng.below(200) as i16 - 100;
                    audio.reverse = self.rng.flip();
                    audio.gain_millibels = self.rng.below(8400) as i16 - 6000;
                    if self.rng.flip() {
                        audio.stretch_mode = studio_core::StretchMode::Resample;
                    }
                    if self.rng.flip() {
                        audio.stretch = ClipStretch::Ratio {
                            ppm: 500_000 + self.rng.below(1_000_000) as u32,
                        };
                    }
                }
                ClipSource::Audio {
                    channel,
                    offset_frames: self.rng.below(48_000),
                    audio,
                }
            }
            _ => ClipSource::Automation {
                automation: self.automation(),
                offset: Tick(self.rng.below(4) * 96),
            },
        }
    }

    fn clip(&mut self, id: ClipId) -> Clip {
        Clip {
            id,
            track: self.track(),
            start: self.rng.tick(),
            length: Tick(96 * (1 + self.rng.below(16))),
            source: self.clip_source(),
            muted: self.rng.chance(10),
        }
    }

    fn add_clips(&mut self) -> Edit {
        let clips = (0..1 + self.rng.below(3))
            .map(|_| {
                let id = self.project.allocate_clip_id();
                self.clip(id)
            })
            .collect();
        Edit::AddClips { clips }
    }

    fn remove_clips(&mut self) -> Edit {
        let mut ids: Vec<_> = self
            .clip_ids()
            .into_iter()
            .filter(|_| self.rng.chance(30))
            .collect();
        if self.missing() {
            ids.push(ClipId(self.missing_id()));
        }
        Edit::RemoveClips { ids }
    }

    fn replace_clips(&mut self) -> Edit {
        let existing = self.project.playlist.clips.clone();
        let mut clips = Vec::new();
        for mut clip in existing {
            if !self.rng.chance(30) {
                continue;
            }
            match self.rng.below(3) {
                0 => clip.start = self.rng.tick(),
                1 => clip.muted = !clip.muted,
                _ => clip.track = self.track(),
            }
            clips.push(clip);
        }
        if self.missing() {
            let id = ClipId(self.missing_id());
            clips.push(self.clip(id));
        }
        Edit::ReplaceClips { clips }
    }

    fn add_marker(&mut self) -> Edit {
        let id = self.project.allocate_marker_id();
        Edit::AddMarker {
            marker: TimeMarker {
                id,
                at: self.rng.tick(),
                name: self.rng.name(),
                action: MarkerAction::default(),
                signature: None,
            },
        }
    }

    fn set_marker(&mut self) -> Edit {
        let field = if self.rng.flip() {
            MarkerField::Name(self.rng.name())
        } else {
            MarkerField::At(self.rng.tick())
        };
        Edit::SetMarker {
            id: self.marker(),
            field,
        }
    }

    fn loop_region(&mut self) -> Edit {
        let region = if self.rng.chance(20) {
            None
        } else {
            let start = self.rng.tick();
            // Equal ends now and then, which the edit refuses.
            let end = Tick(start.0 + self.rng.below(4) * 96);
            Some(LoopRegion { start, end })
        };
        Edit::SetLoopRegion { region }
    }

    fn automation_target(&mut self) -> AutomationTarget {
        match self.rng.below(4) {
            0 => AutomationTarget::Channel {
                channel: self.channel(),
                param: [
                    ChannelAutomation::Volume,
                    ChannelAutomation::Pan,
                    ChannelAutomation::Pitch,
                ][self.rng.index(3)],
            },
            1 => AutomationTarget::MixerTrack {
                track: MixerTrackIndex(self.rng.index(self.project.mixer.tracks.len()) as u16),
                param: if self.rng.flip() {
                    MixerAutomation::Volume
                } else {
                    MixerAutomation::Pan
                },
            },
            2 => AutomationTarget::Processor {
                owner: self.processor_key(),
                param: ParamId(self.rng.below(8) as u32),
            },
            _ => AutomationTarget::Tempo,
        }
    }

    fn points(&mut self) -> Vec<AutomationPoint> {
        let shapes = [
            CurveShape::Single,
            CurveShape::Hold,
            CurveShape::Smooth,
            CurveShape::Stairs,
            CurveShape::DoubleCurve,
            CurveShape::Pulse,
        ];
        (0..1 + self.rng.below(5))
            .map(|_| AutomationPoint {
                time: self.rng.tick(),
                value: self.rng.unit(0.0, 1.0),
                shape: shapes[self.rng.index(shapes.len())],
                tension: self.rng.unit(-1.0, 1.0),
            })
            .collect()
    }

    fn add_automation(&mut self) -> Edit {
        let id = self.project.allocate_automation_id();
        let automation = Automation {
            id,
            name: self.rng.name(),
            color: self.rng.color(),
            target: self.automation_target(),
            points: self.points(),
            pattern: None,
        };
        Edit::AddAutomation {
            automation,
            index: self.position(self.project.automation.len()),
        }
    }

    fn set_automation(&mut self) -> Edit {
        let field = match self.rng.below(4) {
            0 => AutomationField::Name(self.rng.name()),
            1 => AutomationField::Color(self.rng.color()),
            2 => AutomationField::Target(self.automation_target()),
            _ => AutomationField::Points(self.points()),
        };
        Edit::SetAutomation {
            id: self.automation(),
            field,
        }
    }

    /// A take group as loop recording leaves it: the active take holds a
    /// copy of the pattern's lanes of the recorded channels.
    fn add_take_group(&mut self) -> Edit {
        let id = self.project.allocate_take_group_id();
        let source = if self.rng.flip() {
            let pattern = self.pattern();
            let mut channels: Vec<_> = (0..1 + self.rng.below(2)).map(|_| self.channel()).collect();
            // Recording keeps only channels that exist.
            channels.retain(|&id| self.project.channel(id).is_some());
            channels.sort();
            channels.dedup();
            let live: Vec<PatternLane> = self
                .project
                .pattern(pattern)
                .map(|p| {
                    p.lanes
                        .iter()
                        .filter(|lane| channels.contains(&lane.channel))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let mut takes = vec![NoteTake { lanes: live }];
            for _ in 0..1 + self.rng.below(2) {
                // Recording sorts each lane, as the pattern keeps it.
                let mut lanes = Vec::new();
                for &channel in &channels {
                    let mut notes = self.notes();
                    notes.sort_by_key(|note| (note.start, note.id));
                    lanes.push(PatternLane { channel, notes });
                }
                takes.push(NoteTake { lanes });
            }
            TakeSource::Notes { pattern, takes }
        } else {
            let clips = self
                .clip_ids()
                .into_iter()
                .filter(|_| self.rng.chance(30))
                .take(4)
                .collect();
            TakeSource::Audio { clips }
        };
        let group = TakeGroup {
            id,
            active: 0,
            source,
        };
        Edit::AddTakeGroup {
            group,
            index: self.position(self.project.takes.len()),
        }
    }

    fn select_take(&mut self) -> Edit {
        let group = self.take_group();
        let len = self
            .project
            .takes
            .iter()
            .find(|g| g.id == group)
            .map_or(1, TakeGroup::len);
        Edit::SelectTake {
            group,
            take: self.rng.index(len + 1) as u32,
        }
    }

    fn set_mixer_track(&mut self) -> Edit {
        let monitors = [MonitorMode::Off, MonitorMode::On, MonitorMode::Auto];
        let field = match self.rng.below(15) {
            0 => MixerTrackField::Name(self.rng.name()),
            1 => MixerTrackField::Color(self.rng.color()),
            2 => MixerTrackField::Volume(self.rng.unit(0.0, 2.0)),
            3 => MixerTrackField::Pan(self.rng.unit(-1.0, 1.0)),
            4 => MixerTrackField::Muted(self.rng.flip()),
            5 => MixerTrackField::Solo(self.rng.flip()),
            6..=7 => MixerTrackField::RouteTo(self.mixer_track()),
            8 => MixerTrackField::PhaseInverted(self.rng.flip()),
            9 => MixerTrackField::SwapStereo(self.rng.flip()),
            10 => MixerTrackField::StereoSeparation(self.rng.unit(-1.0, 1.0)),
            11 => MixerTrackField::EffectsBypassed(self.rng.flip()),
            12 => MixerTrackField::Armed(self.rng.flip()),
            13 => MixerTrackField::Input(self.rng.flip().then(|| self.rng.below(4) as u8)),
            _ if self.rng.flip() => MixerTrackField::Monitor(monitors[self.rng.index(3)]),
            _ => MixerTrackField::RecordWet(self.rng.flip()),
        };
        Edit::SetMixerTrack {
            index: self.mixer_track(),
            field,
        }
    }

    fn set_sends(&mut self) -> Edit {
        let sends = (0..self.rng.below(3))
            .map(|_| MixerSend {
                to: self.mixer_track(),
                level: self.rng.unit(0.0, 2.0),
                sidechain: self.rng.chance(20),
            })
            .collect();
        Edit::SetMixerSends {
            index: self.mixer_track(),
            sends,
        }
    }

    fn target_links(&mut self, outputs: u8) -> Vec<TargetLink> {
        let mut links: Vec<TargetLink> = Vec::new();
        for _ in 0..self.rng.below(3) {
            let target = self.automation_target();
            if links.iter().any(|link| link.target == target) {
                continue;
            }
            links.push(TargetLink {
                output: self.rng.below(u64::from(outputs)) as u8,
                target,
                min: self.rng.unit(0.0, 1.0),
                max: self.rng.unit(0.0, 1.0),
                curve: self.rng.unit(-1.0, 1.0),
            });
        }
        links
    }

    fn controller_kind(&mut self) -> ControllerKind {
        match self.rng.below(5) {
            0 => {
                let mut peak = studio_core::PeakSettings::new(self.mixer_track());
                peak.base = self.rng.unit(0.0, 1.0);
                ControllerKind::Peak(peak)
            }
            1 => ControllerKind::Envelope(EnvelopeSettings::new(self.channel())),
            2 => {
                let mut keys = KeyboardSettings::new(self.channel());
                keys.key_low = self.rng.below(64) as u8;
                ControllerKind::Keyboard(keys)
            }
            3 => ControllerKind::Formula(FormulaSettings::default()),
            _ => ControllerKind::Xy(XySettings {
                x: self.rng.unit(0.0, 1.0),
                y: self.rng.unit(0.0, 1.0),
            }),
        }
    }

    fn add_controller(&mut self) -> Edit {
        let id = self.project.allocate_controller_id();
        let kind = self.controller_kind();
        let mut controller = Controller::new(id, self.rng.name(), kind);
        controller.targets = self.target_links(controller.kind.tag().outputs());
        Edit::AddController {
            controller,
            index: self.position(self.project.controllers.len()),
        }
    }

    fn set_controller(&mut self) -> Edit {
        let field = match self.rng.below(8) {
            0 => ControllerField::Name(self.rng.name()),
            1 => ControllerField::Source(self.mixer_track()),
            2 => ControllerField::Base(self.rng.unit(0.0, 1.0)),
            3 => ControllerField::Tension(self.rng.unit(-1.0, 1.0)),
            4..=5 => ControllerField::Targets(self.target_links(1)),
            6 => {
                let lfo = studio_core::Lfo {
                    amount: self.rng.unit(-1.0, 1.0),
                    ..Default::default()
                };
                ControllerField::Lfo(lfo)
            }
            _ => ControllerField::Kind(self.controller_kind()),
        };
        Edit::SetController {
            id: self.controller(),
            field,
        }
    }

    fn add_effect(&mut self) -> Edit {
        let id = self.project.allocate_effect_slot_id();
        let mut slot = EffectSlot::new(id, self.processor());
        slot.mix = self.rng.unit(0.0, 1.0);
        let track = self.mixer_track();
        let len = self
            .project
            .mixer_track(track)
            .map_or(0, |strip| strip.effects.len());
        Edit::AddEffect {
            track,
            slot,
            index: self.position(len),
        }
    }

    fn set_effect(&mut self) -> Edit {
        let field = match self.rng.below(3) {
            0 => EffectField::Enabled(self.rng.flip()),
            1 => EffectField::Mix(self.rng.unit(0.0, 1.0)),
            _ => EffectField::Name(self.rng.flip().then(|| self.rng.name())),
        };
        Edit::SetEffect {
            id: self.effect(),
            field,
        }
    }

    fn set_param(&mut self) -> Edit {
        Edit::SetProcessorParam {
            target: self.processor_key(),
            param: ParamId(self.rng.below(8) as u32),
            value: self
                .rng
                .chance(80)
                .then(|| self.rng.below(100) as f64 / 100.0),
        }
    }

    fn set_processor(&mut self) -> Edit {
        if self.rng.flip() {
            return Edit::SetProcessorSandbox {
                target: self.processor_key(),
                sandbox: self.rng.flip().then(|| self.rng.flip()),
            };
        }
        Edit::SetProcessor {
            target: self.processor_key(),
            config: self.processor(),
        }
    }

    fn settings(&mut self) -> Edit {
        if self.rng.chance(20) {
            return Edit::SetMpe {
                mpe: studio_core::MpeSettings {
                    mode: studio_core::MpeMode::ALL[self.rng.index(4)],
                    members: self.rng.below(17) as u8,
                    bend_range: self.rng.below(100) as u8,
                },
            };
        }
        if self.rng.flip() {
            return Edit::SetTempo {
                tempo: Bpm(60.0 + self.rng.below(1200) as f64 / 10.0),
            };
        }
        Edit::SetTimeSignature {
            signature: TimeSignature {
                numerator: self.rng.below(17) as u8,
                denominator: [1, 2, 4, 8, 16, 3][self.rng.index(6)],
            },
        }
    }

    fn set_links(&mut self) -> Edit {
        let mut links: Vec<ControllerLink> = Vec::new();
        for _ in 0..self.rng.below(4) {
            let target = match self.rng.below(3) {
                0 => LinkTarget::Value(self.automation_target()),
                1 => LinkTarget::Action(LinkAction::MixerSend {
                    track: self.mixer_track(),
                    to: self.mixer_track(),
                }),
                _ => LinkTarget::Action(LinkAction::Transport(
                    [
                        TransportControl::Play,
                        TransportControl::Stop,
                        TransportControl::Record,
                    ][self.rng.index(3)],
                )),
            };
            let link = ControllerLink {
                midi_channel: self.rng.flip().then(|| self.rng.below(16) as u8),
                cc: self.rng.below(128) as u8,
                target,
                source: if self.rng.chance(20) {
                    LinkSource::Note
                } else {
                    LinkSource::Cc
                },
                min: self.rng.unit(0.0, 1.0),
                max: self.rng.unit(0.0, 1.0),
                curve: Default::default(),
                pickup: self.rng.flip(),
                encoder: Default::default(),
                feedback: self.rng.flip(),
            };
            if links.iter().any(|other| other.same_control(&link)) {
                continue;
            }
            links.push(link);
        }
        Edit::SetControllerLinks { links }
    }

    fn add_sample(&mut self) -> Edit {
        let id = self.project.allocate_sample_id();
        Edit::AddSample {
            sample: SampleRef {
                id,
                // Absolute on every platform: on Windows a path without a
                // drive is not, and saving gives it the current one.
                path: std::env::temp_dir()
                    .join(MISSING_SAMPLE_DIR)
                    .join(format!("s{}.wav", id.0)),
                relative_path: None,
            },
        }
    }

    fn pitch_edit(&mut self) -> Edit {
        let ids = self.clip_ids();
        let clip = self.rng.pick(&ids).copied().unwrap_or(ClipId(1));
        let edit = self.rng.chance(80).then(|| PitchEdit {
            clip,
            source: self.sample(),
            played: self.sample(),
            sheet: PitchSheet {
                frames: 48_000,
                settings: PitchSettings::default(),
                notes: vec![PitchNote {
                    shift: self.rng.unit(-12.0, 12.0),
                    ..PitchNote::unedited(0, 24_000, 60.0)
                }],
            },
        });
        Edit::SetPitchEdit { clip, edit }
    }

    fn panel_layout(&mut self) -> Edit {
        let mut panels = Vec::new();
        for kind in [PanelKind::Playlist, PanelKind::Mixer, PanelKind::PianoRoll] {
            if self.rng.flip() {
                panels.push(PanelGeometry {
                    kind,
                    x: self.rng.below(800) as f32,
                    y: self.rng.below(600) as f32,
                    width: 100.0 + self.rng.below(800) as f32,
                    height: 100.0 + self.rng.below(600) as f32,
                    visible: self.rng.flip(),
                });
            }
        }
        Edit::SetPanelLayout {
            layout: PanelLayout { panels },
        }
    }
}
