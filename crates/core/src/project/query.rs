//! Lookups by id.

use crate::ids::{ChannelId, ClipId, MixerTrackIndex, PatternId, PlaylistTrackId, SampleId};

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
}

impl Pattern {
    /// The lane of a channel, if it has notes.
    pub fn lane(&self, channel: ChannelId) -> Option<&PatternLane> {
        self.lanes.iter().find(|lane| lane.channel == channel)
    }
}
