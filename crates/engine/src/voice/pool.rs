//! The fixed set of sampler voices.

use studio_core::{Garbage, MAX_CHANNELS, MAX_VOICES, PlaylistTrackId, RenderChannel};

use super::sampler::{Voice, VoiceOrigin, VoiceStart, voice_gains};
use crate::config::{DECLICK_SECONDS, SEMITONES_PER_OCTAVE};
use crate::mixer::mixer::Mixer;
use crate::mixer::smoothing::ramp_frames;
use crate::renderer::renderer::trash::Trash;

/// Length of the release fade in frames.
pub(crate) fn declick_frames(sample_rate: u32) -> u32 {
    ((f64::from(sample_rate) * DECLICK_SECONDS).round() as u32).max(1)
}

/// `MAX_VOICES` slots, allocated once.
pub(crate) struct VoicePool {
    slots: Vec<Option<Voice>>,
    started: u64,
    declick: u32,
    ramp: u32,
}

/// Gain and mute of a voice's channel.
fn channel_gains(channel: &RenderChannel, note_pan: f32) -> (f32, f32) {
    let volume = if channel.muted {
        0.0
    } else {
        channel.volume.max(0.0)
    };
    voice_gains(volume, channel.pan + note_pan)
}

impl VoicePool {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            slots: std::iter::repeat_with(|| None).take(MAX_VOICES).collect(),
            started: 0,
            declick: declick_frames(sample_rate),
            ramp: ramp_frames(sample_rate),
        }
    }

    /// Starts a voice in a slot from `reserve`.
    pub(crate) fn start(&mut self, slot: usize, start: VoiceStart, channel: &RenderChannel) {
        self.started += 1;
        let mut voice = Voice::new(start, self.declick);
        voice.age = self.started;
        voice.snap_gains(channel_gains(channel, voice.note_pan));
        self.slots[slot] = Some(voice);
    }

    /// An empty slot, stealing the oldest released voice, then the oldest. Call
    /// before cloning a buffer, so a note that cannot play never holds one.
    /// `None` only when every slot is busy and none can be handed back.
    pub(crate) fn reserve(&mut self, trash: &mut Trash) -> Option<usize> {
        if let Some(index) = self.slots.iter().position(Option::is_none) {
            return Some(index);
        }
        if !trash.has_room() {
            return None;
        }
        let victim = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.as_ref().map(|voice| (index, voice)))
            .min_by_key(|(_, voice)| (!voice.released(), voice.age))
            .map(|(index, _)| index)?;
        if let Some(voice) = self.slots[victim].take() {
            trash.discard(Garbage::Sample(voice.buffer));
        }
        Some(victim)
    }

    /// Releases every voice that matches.
    pub(crate) fn release_where(&mut self, matches: impl Fn(&Voice) -> bool) {
        for voice in self.slots.iter_mut().flatten() {
            if matches(voice) {
                voice.release();
            }
        }
    }

    /// Releases the note voices of a channel, scheduled and live, for cut
    /// groups and mono. Audio clips and previews keep playing.
    pub(crate) fn release_notes(&mut self, channel: u32) {
        self.release_where(|voice| {
            voice.channel == channel
                && matches!(voice.origin, VoiceOrigin::Note | VoiceOrigin::Live)
        });
    }

    /// Whether an unreleased voice already plays this clip.
    pub(crate) fn plays_clip(
        &self,
        channel: u32,
        origin: VoiceOrigin,
        owner: Option<PlaylistTrackId>,
    ) -> bool {
        self.slots.iter().flatten().any(|voice| {
            voice.channel == channel
                && voice.origin == origin
                && voice.owner == owner
                && !voice.released()
        })
    }

    /// Releases the audio clips launched on a track. Its notes keep playing.
    pub(crate) fn release_clips_of(&mut self, owner: PlaylistTrackId) {
        self.release_where(|voice| {
            voice.owner == Some(owner) && matches!(voice.origin, VoiceOrigin::Clip { .. })
        });
    }

    /// Follows channel changes. Voices of vanished channels are released.
    pub(crate) fn refresh_gains(&mut self, channels: &[RenderChannel]) {
        for voice in self.slots.iter_mut().flatten() {
            match channels.get(voice.channel as usize) {
                Some(channel) => voice.set_gains(channel_gains(channel, voice.note_pan), self.ramp),
                None => voice.release(),
            }
        }
    }

    pub(crate) fn stretch(&mut self, ratio: f64) {
        for voice in self.slots.iter_mut().flatten() {
            voice.stretch(ratio);
        }
    }

    /// Mixes every voice into its channel's bus and records channel peaks.
    pub(crate) fn render(
        &mut self,
        channels: &[RenderChannel],
        bends: &[f32; MAX_CHANNELS],
        mixer: &mut Mixer,
        offset: usize,
        frames: usize,
        activity: &mut [f32; MAX_CHANNELS],
    ) {
        for voice in self.slots.iter_mut().flatten() {
            let index = voice.channel as usize;
            let channel = channels.get(index);
            let track = channel.map_or(0, |channel| channel.mixer_track);
            let bend = bends.get(index).copied().unwrap_or(0.0);
            let pitch = channel.map_or(0.0, |channel| f64::from(channel.pitch + bend));
            voice.bend = if pitch == 0.0 {
                1.0
            } else {
                2.0_f64.powf(pitch / SEMITONES_PER_OCTAVE)
            };
            let bus = mixer.bus_index(track);
            let peak = voice.render(mixer.bus(bus, offset, frames));
            if let Some(level) = activity.get_mut(index) {
                *level = level.max(peak.left).max(peak.right);
            }
        }
    }

    /// Hands the buffers of finished voices back. A voice whose buffer cannot be
    /// handed back keeps its slot until it can.
    pub(crate) fn reap(&mut self, trash: &mut Trash) {
        for slot in &mut self.slots {
            if slot.as_ref().is_some_and(Voice::finished)
                && trash.has_room()
                && let Some(voice) = slot.take()
            {
                trash.discard(Garbage::Sample(voice.buffer));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn active(&self) -> usize {
        self.slots.iter().flatten().count()
    }
}
