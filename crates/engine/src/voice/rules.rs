//! Starting a note under its channel's voice rules: cut groups, mono,
//! portamento and the arpeggiator. Scheduled notes, arpeggio steps and live
//! notes all start here.

use std::sync::Arc;

use studio_core::{MAX_CHANNELS, RenderSong};

use super::arp::{ArpNote, Arpeggiator};
use super::pool::VoicePool;
use super::sampler::{VoiceGlide, VoiceOrigin, VoiceStart, pitch_ratio};
use crate::config::MILLIS_PER_SECOND;
use crate::processors::rack::ProcessorRack;
use crate::renderer::renderer::trash::Trash;

/// Per-channel state the voice rules keep between notes.
pub(crate) struct VoiceRules {
    /// The key each channel played last, where portamento glides from.
    last_key: [Option<u8>; MAX_CHANNELS],
    pub(crate) arps: Arpeggiator,
}

/// A note to start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NotePlay {
    pub(crate) channel: u32,
    pub(crate) key: u8,
    pub(crate) velocity: f32,
    /// Note-off velocity of a scheduled note.
    pub(crate) release: f32,
    pub(crate) pan: f32,
    /// Frames until the note off. `None` is a live note, ended by a command.
    pub(crate) length: Option<u64>,
    /// Frame in the block where the note starts.
    pub(crate) offset: usize,
}

/// What starting a note drives.
pub(crate) struct Players<'a> {
    pub(crate) song: &'a RenderSong,
    pub(crate) voices: &'a mut VoicePool,
    pub(crate) processors: &'a mut ProcessorRack,
    pub(crate) trash: &'a mut Trash,
    pub(crate) rules: &'a mut VoiceRules,
    pub(crate) sample_rate: u32,
}

impl VoiceRules {
    pub(crate) fn new() -> Self {
        Self {
            last_key: [None; MAX_CHANNELS],
            arps: Arpeggiator::new(),
        }
    }

    /// Forgets held arpeggio keys and glide origins, for stop, seek and
    /// song changes, after which channel indices may differ.
    pub(crate) fn reset(&mut self) {
        self.arps.clear();
        self.last_key = [None; MAX_CHANNELS];
    }
}

impl Players<'_> {
    /// Starts a scheduled note, or hands it to the channel's arpeggiator.
    pub(crate) fn schedule(&mut self, note: NotePlay) {
        let Some(channel) = self.song.channels.get(note.channel as usize) else {
            return;
        };
        if let Some(frames) = note.length
            && channel.voice.arp.enabled()
        {
            let held = ArpNote {
                key: note.key,
                velocity: note.velocity,
                release: note.release,
                pan: note.pan,
            };
            self.rules.arps.hold(note.channel, held, frames);
            return;
        }
        self.play(note);
    }

    /// Starts a note now, after its cut group and mono rule release what
    /// they silence.
    pub(crate) fn play(&mut self, note: NotePlay) {
        let song = self.song;
        let Some(channel) = song.channels.get(note.channel as usize) else {
            return;
        };
        let voice = channel.voice;
        if voice.cut > 0 {
            for (index, other) in song.channels.iter().enumerate() {
                if other.voice.cut_by == voice.cut {
                    self.silence(index as u32, note.offset);
                }
            }
        }
        if voice.mono {
            self.silence(note.channel, note.offset);
        }
        let previous = self
            .rules
            .last_key
            .get_mut(note.channel as usize)
            .and_then(|last| last.replace(note.key));
        if let Some(slot) = channel.instrument {
            // Instruments get no glide: a pitch bend only reaches a few
            // semitones, so mono is all the engine can add.
            self.processors.note_on(
                slot,
                note.offset,
                note.key,
                note.velocity,
                note.release,
                note.length,
            );
            return;
        }
        let Some(buffer) = &channel.sample else {
            return;
        };
        let glide_frames = (f64::from(voice.slide_ms) * f64::from(self.sample_rate)
            / f64::from(MILLIS_PER_SECOND))
        .round() as u32;
        let glide = previous
            .filter(|previous| voice.porta && *previous != note.key && glide_frames > 0)
            .map(|previous| VoiceGlide {
                from: pitch_ratio(previous, note.key),
                frames: glide_frames,
            });
        let step = pitch_ratio(note.key, channel.root_key) * f64::from(buffer.sample_rate)
            / f64::from(self.sample_rate);
        let Some(slot) = self.voices.reserve(self.trash) else {
            return;
        };
        let origin = if note.length.is_some() {
            VoiceOrigin::Note
        } else {
            VoiceOrigin::Live
        };
        self.voices.start(
            slot,
            VoiceStart {
                buffer: Arc::clone(buffer),
                origin,
                channel: note.channel,
                key: note.key,
                position: 0.0,
                step,
                velocity: note.velocity,
                note_pan: note.pan,
                release_in: note.length,
                glide,
                envelope: None,
            },
            channel,
        );
    }

    /// Releases every note a channel plays.
    fn silence(&mut self, index: u32, offset: usize) {
        self.voices.release_notes(index);
        if let Some(slot) = self
            .song
            .channels
            .get(index as usize)
            .and_then(|channel| channel.instrument)
        {
            self.processors.release_slot(slot, offset);
        }
    }

    /// Plays the arpeggio steps due now.
    pub(crate) fn fire_arps(&mut self, offset: usize, frames_per_tick: f64) {
        if !self.rules.arps.active() {
            return;
        }
        let song = self.song;
        for (index, channel) in song.channels.iter().enumerate() {
            let settings = channel.voice.arp;
            if !settings.enabled() {
                continue;
            }
            let step_frames = (f64::from(settings.time_ticks) * frames_per_tick).round() as u64;
            let Some(step) = self.rules.arps.fire(index as u32, &settings, step_frames) else {
                continue;
            };
            self.play(NotePlay {
                channel: step.channel,
                key: step.note.key,
                velocity: step.note.velocity,
                release: step.note.release,
                pan: step.note.pan,
                length: Some(step.frames),
                offset,
            });
        }
    }
}
