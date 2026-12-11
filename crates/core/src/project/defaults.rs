//! Constructors for new projects and their parts.

use studio_plugin::ProcessorConfig;

use crate::automation::{Automation, AutomationPoint, AutomationTarget, CurveShape};
use crate::color::Rgb;
use crate::config::*;
use crate::ids::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex, NoteId,
    PatternId, PlaylistTrackId, SampleId, TakeGroupId,
};

use super::types::*;
use super::voice::ChannelVoice;
use crate::time::Tick;

impl Project {
    /// A new project with FL's default template content.
    pub fn new_default() -> Self {
        let mut project = Self {
            format_version: PROJECT_FORMAT_VERSION,
            meta: ProjectMeta {
                name: DEFAULT_PROJECT_NAME.to_owned(),
                ..ProjectMeta::default()
            },
            tempo: Default::default(),
            time_signature: Default::default(),
            swing: 0.0,
            channels: Vec::new(),
            patterns: Vec::new(),
            playlist: Playlist::default(),
            automation: Vec::new(),
            mixer: Mixer::new_default(),
            controllers: Vec::new(),
            samples: Vec::new(),
            panels: PanelLayout {
                panels: DEFAULT_PANELS.to_vec(),
            },
            controller_links: Vec::new(),
            takes: Vec::new(),
            next_id: 1,
        };
        for name in DEFAULT_CHANNEL_NAMES {
            let id = project.allocate_channel_id();
            project.channels.push(Channel::sampler(id, name));
        }
        let id = project.allocate_pattern_id();
        project.patterns.push(Pattern::numbered(id, 1));
        for number in 1..=DEFAULT_PLAYLIST_TRACKS {
            let id = project.allocate_playlist_track_id();
            project
                .playlist
                .tracks
                .push(PlaylistTrack::numbered(id, number));
        }
        project
    }

    /// Hands out an id that no earlier call returned. Saved with the project.
    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// The next id `allocate_id` hands out. Save it before planning a change
    /// and pass it to `restore_id_counter` if the change is refused.
    pub fn id_counter(&self) -> u64 {
        self.next_id
    }

    /// Puts the id counter back to a value from `id_counter`, so a refused
    /// change leaves no gap that a saved file would keep.
    pub fn restore_id_counter(&mut self, saved: u64) {
        self.next_id = saved;
    }

    /// A new automation id.
    pub fn allocate_automation_id(&mut self) -> AutomationId {
        AutomationId(self.allocate_u32_id())
    }

    /// A new take group id.
    pub fn allocate_take_group_id(&mut self) -> TakeGroupId {
        TakeGroupId(self.allocate_u32_id())
    }

    /// A new channel id.
    pub fn allocate_channel_id(&mut self) -> ChannelId {
        ChannelId(self.allocate_u32_id())
    }

    /// A new pattern id.
    pub fn allocate_pattern_id(&mut self) -> PatternId {
        PatternId(self.allocate_u32_id())
    }

    /// A new playlist track id.
    pub fn allocate_playlist_track_id(&mut self) -> PlaylistTrackId {
        PlaylistTrackId(self.allocate_u32_id())
    }

    /// A new time marker id.
    pub fn allocate_marker_id(&mut self) -> MarkerId {
        MarkerId(self.allocate_id())
    }

    /// A new clip id.
    pub fn allocate_clip_id(&mut self) -> ClipId {
        ClipId(self.allocate_id())
    }

    /// A new note id.
    pub fn allocate_note_id(&mut self) -> NoteId {
        NoteId(self.allocate_id())
    }

    /// A new sample id.
    pub fn allocate_sample_id(&mut self) -> SampleId {
        SampleId(self.allocate_id())
    }

    /// A new peak controller id.
    pub fn allocate_controller_id(&mut self) -> ControllerId {
        ControllerId(self.allocate_u32_id())
    }

    /// A new effect slot id.
    pub fn allocate_effect_slot_id(&mut self) -> EffectSlotId {
        EffectSlotId(self.allocate_id())
    }

    // The counter is shared by every id type, so reaching u32::MAX takes
    // billions of allocations. Saturating keeps this infallible.
    fn allocate_u32_id(&mut self) -> u32 {
        u32::try_from(self.allocate_id()).unwrap_or(u32::MAX)
    }
}

impl Channel {
    /// An empty sampler channel with default settings, routed to master.
    pub fn sampler(id: ChannelId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            color: DEFAULT_CHANNEL_COLOR,
            kind: ChannelKind::Sampler {
                sample: None,
                root_key: DEFAULT_ROOT_KEY,
            },
            volume: DEFAULT_CHANNEL_VOLUME,
            pan: 0.0,
            muted: false,
            mixer_track: MixerTrackIndex::MASTER,
            voice: ChannelVoice::default(),
        }
    }

    /// A layer channel with default settings that plays `children`.
    pub fn layer(id: ChannelId, name: impl Into<String>, children: Vec<ChannelId>) -> Self {
        Self {
            kind: ChannelKind::Layer { children },
            ..Self::sampler(id, name)
        }
    }

    /// The children of a layer channel; empty for any other kind.
    pub fn layer_children(&self) -> &[ChannelId] {
        match &self.kind {
            ChannelKind::Layer { children } => children,
            _ => &[],
        }
    }

    /// An instrument channel with default settings, routed to master.
    pub fn instrument(id: ChannelId, name: impl Into<String>, processor: ProcessorConfig) -> Self {
        Self {
            kind: ChannelKind::Instrument { processor },
            ..Self::sampler(id, name)
        }
    }

    /// The processor of an instrument channel.
    pub fn processor(&self) -> Option<&ProcessorConfig> {
        match &self.kind {
            ChannelKind::Instrument { processor } => Some(processor),
            ChannelKind::Sampler { .. }
            | ChannelKind::AudioClip { .. }
            | ChannelKind::Layer { .. } => None,
        }
    }
}

impl EffectSlot {
    /// An enabled, fully wet slot.
    pub fn new(id: EffectSlotId, processor: ProcessorConfig) -> Self {
        Self {
            id,
            processor,
            enabled: true,
            mix: DEFAULT_EFFECT_MIX,
            name: None,
        }
    }
}

impl PeakController {
    /// A controller with default settings that follows `source` and drives
    /// nothing yet.
    pub fn new(id: ControllerId, name: impl Into<String>, source: MixerTrackIndex) -> Self {
        Self {
            id,
            name: name.into(),
            source,
            base: DEFAULT_PEAK_BASE,
            volume: DEFAULT_PEAK_VOLUME,
            tension: 0.0,
            attack_ms: DEFAULT_PEAK_ATTACK_MS,
            release_ms: DEFAULT_PEAK_RELEASE_MS,
            targets: Vec::new(),
        }
    }

    /// Knob position, 0.0 to 1.0, for a follower level, 0.0 to 1.0.
    pub fn output(&self, level: f32) -> f32 {
        crate::automation::peak_output(self.base, self.volume, self.tension, level)
    }
}

impl Pattern {
    /// An empty pattern named by its position, starting at 1.
    pub fn numbered(id: PatternId, number: usize) -> Self {
        Self {
            id,
            name: format!("{PATTERN_NAME_PREFIX} {number}"),
            color: DEFAULT_PATTERN_COLOR,
            length: PatternLength::Auto,
            lanes: Vec::new(),
        }
    }
}

impl PlaylistTrack {
    /// A playlist track named by its position, starting at 1.
    pub fn numbered(id: PlaylistTrackId, number: usize) -> Self {
        Self {
            id,
            name: format!("{PLAYLIST_TRACK_NAME_PREFIX} {number}"),
            color: DEFAULT_PLAYLIST_TRACK_COLOR,
            muted: false,
            height: TrackHeight::Normal,
            mode: TrackMode::Normal,
        }
    }
}

impl MixerTrack {
    /// A strip at unity gain, routed to master.
    pub fn new(name: impl Into<String>, color: Rgb) -> Self {
        Self {
            name: name.into(),
            color,
            volume: DEFAULT_MIXER_VOLUME,
            pan: 0.0,
            muted: false,
            solo: false,
            route_to: MixerTrackIndex::MASTER,
            effects: Vec::new(),
            sends: Vec::new(),
            phase_inverted: false,
            swap_stereo: false,
            stereo_separation: DEFAULT_STEREO_SEPARATION,
            effects_bypassed: false,
            armed: false,
            input: None,
            monitor: MonitorMode::Off,
        }
    }
}

impl Mixer {
    /// Master plus every insert.
    pub fn new_default() -> Self {
        let master = MixerTrack::new(MASTER_TRACK_NAME, DEFAULT_MIXER_TRACK_COLOR);
        let inserts = (1..MAX_MIXER_TRACKS).map(|number| {
            MixerTrack::new(
                format!("{INSERT_NAME_PREFIX} {number}"),
                DEFAULT_MIXER_TRACK_COLOR,
            )
        });
        Self {
            tracks: std::iter::once(master).chain(inserts).collect(),
        }
    }
}

impl Automation {
    /// An envelope that holds `value` from its start to `length`.
    pub fn flat(
        id: AutomationId,
        name: impl Into<String>,
        target: AutomationTarget,
        value: f32,
        length: Tick,
    ) -> Self {
        let point = |time| AutomationPoint {
            time,
            value: value.clamp(0.0, 1.0),
            shape: CurveShape::Single,
            tension: 0.0,
        };
        Self {
            id,
            name: name.into(),
            color: DEFAULT_AUTOMATION_COLOR,
            target,
            points: vec![point(Tick::ZERO), point(length)],
        }
    }
}
