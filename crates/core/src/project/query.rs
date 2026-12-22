//! Lookups by id.

use studio_plugin::ProcessorConfig;
use studio_plugin::chain::NodeId;

use crate::automation::Automation;
use crate::ids::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MixerTrackIndex, PatternId,
    PlaylistTrackId, SampleId,
};
use crate::time::{Tick, TimeSignature, step_to_tick, ticks_per_bar};

use super::types::*;

impl Project {
    /// Position of a channel in the rack.
    pub fn channel_index(&self, id: ChannelId) -> Option<usize> {
        self.channels.iter().position(|channel| channel.id == id)
    }

    /// A channel by id.
    pub fn channel(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    /// Position of an automation envelope in the project list.
    pub fn automation_index(&self, id: AutomationId) -> Option<usize> {
        self.automation
            .iter()
            .position(|automation| automation.id == id)
    }

    /// An automation envelope by id.
    pub fn automation(&self, id: AutomationId) -> Option<&Automation> {
        self.automation
            .iter()
            .find(|automation| automation.id == id)
    }

    /// Position of an internal controller in the project list.
    pub fn controller_index(&self, id: ControllerId) -> Option<usize> {
        self.controllers
            .iter()
            .position(|controller| controller.id == id)
    }

    /// An internal controller by id.
    pub fn controller(&self, id: ControllerId) -> Option<&crate::controller::Controller> {
        self.controllers
            .iter()
            .find(|controller| controller.id == id)
    }

    /// Position of a pattern in the selector.
    pub fn pattern_index(&self, id: PatternId) -> Option<usize> {
        self.patterns.iter().position(|pattern| pattern.id == id)
    }

    /// A pattern by id.
    pub fn pattern(&self, id: PatternId) -> Option<&Pattern> {
        self.patterns.iter().find(|pattern| pattern.id == id)
    }

    /// Position of a playlist track.
    pub fn track_index(&self, id: PlaylistTrackId) -> Option<usize> {
        self.playlist.tracks.iter().position(|track| track.id == id)
    }

    /// A playlist track by id.
    pub fn track(&self, id: PlaylistTrackId) -> Option<&PlaylistTrack> {
        self.playlist.tracks.iter().find(|track| track.id == id)
    }

    /// A clip by id.
    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.playlist.clips.iter().find(|clip| clip.id == id)
    }

    /// A sample reference by id.
    pub fn sample(&self, id: SampleId) -> Option<&SampleRef> {
        self.samples.iter().find(|sample| sample.id == id)
    }

    /// A mixer strip by index.
    pub fn mixer_track(&self, index: MixerTrackIndex) -> Option<&MixerTrack> {
        self.mixer.tracks.get(usize::from(index.0))
    }

    /// The mixer track and chain position of an effect slot.
    pub fn effect_position(&self, id: EffectSlotId) -> Option<(MixerTrackIndex, usize)> {
        self.mixer
            .tracks
            .iter()
            .enumerate()
            .find_map(|(track, strip)| {
                let index = strip.effects.iter().position(|slot| slot.id == id)?;
                Some((MixerTrackIndex(track as u16), index))
            })
    }

    /// An effect slot by id.
    pub fn effect(&self, id: EffectSlotId) -> Option<&EffectSlot> {
        let (track, index) = self.effect_position(id)?;
        self.mixer_track(track)?.effects.get(index)
    }

    /// The processor owned by an instrument channel, an effect slot or a
    /// node of a chain in one of them.
    pub fn processor(&self, key: ProcessorKey) -> Option<&ProcessorConfig> {
        match key {
            ProcessorKey::Channel(id) => self.channel(id)?.processor(),
            ProcessorKey::Effect(id) => Some(&self.effect(id)?.processor),
            ProcessorKey::ChannelNode { node, .. } | ProcessorKey::EffectNode { node, .. } => {
                let host = self.processor(key.host())?;
                host.state.chain.as_ref()?.processor(node)
            }
        }
    }

    /// `processor` for changes that bypass the edit system (edits use
    /// `Edit::SetProcessor`).
    pub fn processor_mut(&mut self, key: ProcessorKey) -> Option<&mut ProcessorConfig> {
        match key {
            ProcessorKey::Channel(id) => {
                let channel = self.channels.iter_mut().find(|channel| channel.id == id)?;
                match &mut channel.kind {
                    ChannelKind::Instrument { processor } => Some(processor),
                    ChannelKind::Sampler { .. }
                    | ChannelKind::AudioClip { .. }
                    | ChannelKind::Layer { .. } => None,
                }
            }
            ProcessorKey::Effect(id) => self
                .mixer
                .tracks
                .iter_mut()
                .flat_map(|track| &mut track.effects)
                .find(|slot| slot.id == id)
                .map(|slot| &mut slot.processor),
            ProcessorKey::ChannelNode { node, .. } | ProcessorKey::EffectNode { node, .. } => {
                let host = self.processor_mut(key.host())?;
                host.state.chain.as_mut()?.processor_mut(node)
            }
        }
    }

    /// Every processor in the project with its owner: instrument channels in
    /// rack order, then effects by track and chain position. Those inside a
    /// chain belong to it and are not listed.
    pub fn processors(&self) -> impl Iterator<Item = (ProcessorKey, &ProcessorConfig)> {
        let instruments = self
            .channels
            .iter()
            .filter_map(|channel| Some((ProcessorKey::Channel(channel.id), channel.processor()?)));
        let effects = self.mixer.tracks.iter().flat_map(|track| {
            track
                .effects
                .iter()
                .map(|slot| (ProcessorKey::Effect(slot.id), &slot.processor))
        });
        instruments.chain(effects)
    }
}

impl ProcessorKey {
    /// The channel or slot, which for a node is the one with the chain.
    #[must_use]
    pub fn host(self) -> Self {
        match self {
            Self::Channel(channel) | Self::ChannelNode { channel, .. } => Self::Channel(channel),
            Self::Effect(slot) | Self::EffectNode { slot, .. } => Self::Effect(slot),
        }
    }

    /// The node, for a plugin inside a chain.
    pub fn node(self) -> Option<NodeId> {
        match self {
            Self::ChannelNode { node, .. } | Self::EffectNode { node, .. } => Some(node),
            Self::Channel(_) | Self::Effect(_) => None,
        }
    }

    /// The key of a node in the chain this channel or slot holds.
    #[must_use]
    pub fn with_node(self, node: NodeId) -> Self {
        match self.host() {
            Self::Effect(slot) => Self::EffectNode { slot, node },
            Self::Channel(channel) => Self::ChannelNode { channel, node },
            other => other,
        }
    }
}

impl Pattern {
    /// Loop and clip length. `Auto` is the end of the last note rounded up to a
    /// bar, at least one bar. Muted notes count, so muting keeps the timing.
    pub fn length_ticks(&self, signature: TimeSignature) -> Tick {
        match self.length {
            PatternLength::Steps(steps) => step_to_tick(u64::from(steps.max(1))),
            PatternLength::Auto => {
                let end = self
                    .lanes
                    .iter()
                    .flat_map(|lane| &lane.notes)
                    .map(|note| note.start.saturating_add(note.length).0)
                    .max()
                    .unwrap_or(0);
                let bar = ticks_per_bar(signature).0.max(1);
                Tick(end.div_ceil(bar).max(1).saturating_mul(bar))
            }
        }
    }

    /// The lane of a channel, if it has notes.
    pub fn lane(&self, channel: ChannelId) -> Option<&PatternLane> {
        self.lanes.iter().find(|lane| lane.channel == channel)
    }
}
