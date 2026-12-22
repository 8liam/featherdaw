//! Starting a note under its channel's voice rules: cut groups, mono,
//! portamento and the arpeggiator. Scheduled notes, arpeggio steps and live
//! notes all start here.

use std::sync::Arc;

use studio_core::{CurveKey, Glide, MAX_CHANNELS, PlaylistTrackId, RenderSong};
use studio_plugin::NoteGlide;

use super::arp::{ArpNote, Arpeggiator};
use super::pool::VoicePool;
use super::sampler::{VoiceGlide, VoiceOrigin, VoiceStart, cents_ratio, pitch_ratio};
use crate::config::MILLIS_PER_SECOND;
use crate::processors::rack::ProcessorRack;
use crate::renderer::renderer::trash::Trash;

/// Per-channel state the voice rules keep between notes.
pub(crate) struct VoiceRules {
    /// The key each channel played last, where portamento glides from.
    last_key: [Option<u8>; MAX_CHANNELS],
    pub(crate) arps: Arpeggiator,
    /// The last note each channel started, for envelope and keyboard
    /// controllers.
    pub(crate) taps: [NoteTap; MAX_CHANNELS],
}

/// The last note a channel started.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct NoteTap {
    /// Notes started so far; a change restarts envelope controllers.
    pub(crate) count: u32,
    pub(crate) key: u8,
    pub(crate) velocity: f32,
    /// Whether the note is still held.
    pub(crate) held: bool,
    /// Frames until a scheduled note ends; `None` for a live note.
    pub(crate) remaining: Option<u64>,
}

impl NoteTap {
    /// Counts down a scheduled note by `frames`, ending it when it runs out.
    pub(crate) fn advance(&mut self, frames: u64) {
        if let Some(remaining) = self.remaining {
            let left = remaining.saturating_sub(frames);
            self.remaining = Some(left);
            if left == 0 {
                self.held = false;
            }
        }
    }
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
    /// The note's Porta or Slide flag.
    pub(crate) glide: Glide,
    /// Playlist track that launched it in performance mode.
    pub(crate) owner: Option<PlaylistTrackId>,
    /// Detune in cents. Sampler voices play it; instruments get the key.
    pub(crate) fine_pitch: f32,
    /// Expression curves of a scheduled note. Only instruments follow them.
    pub(crate) curve: Option<CurveKey>,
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
            taps: [NoteTap::default(); MAX_CHANNELS],
        }
    }

    /// Forgets held arpeggio keys and glide origins, for stop, seek and
    /// song changes, after which channel indices may differ.
    pub(crate) fn reset(&mut self) {
        self.arps.clear();
        self.last_key = [None; MAX_CHANNELS];
        for tap in &mut self.taps {
            tap.held = false;
        }
    }

    /// Records a note start on channel `index` for controllers.
    pub(crate) fn tap(&mut self, index: u32, key: u8, velocity: f32, length: Option<u64>) {
        if let Some(tap) = self.taps.get_mut(index as usize) {
            *tap = NoteTap {
                count: tap.count.wrapping_add(1),
                key,
                velocity,
                held: true,
                remaining: length,
            };
        }
    }

    /// Ends the held live note `key` of channel `index`, if it is the last one.
    pub(crate) fn release_tap(&mut self, index: u32, key: u8) {
        if let Some(tap) = self.taps.get_mut(index as usize)
            && tap.key == key
            && tap.remaining.is_none()
        {
            tap.held = false;
        }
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
                owner: note.owner,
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
        let previous = self
            .rules
            .last_key
            .get(note.channel as usize)
            .copied()
            .flatten();
        let glide_frames = (f64::from(voice.slide_ms) * f64::from(self.sample_rate)
            / f64::from(MILLIS_PER_SECOND))
        .round() as u32;
        // Where a portamento starts: the channel's previous key, for a
        // note flagged Porta or Slide or any note on a porta channel.
        let from = previous.filter(|previous| {
            *previous != note.key && glide_frames > 0 && (voice.porta || note.glide != Glide::Off)
        });
        // A slide on an instrument bends what already sounds, so nothing is
        // cut for it. A sampler slide starts a new gliding voice, and a slide
        // with nowhere to glide from is a plain note: both obey cut and mono.
        let bends = note.glide == Glide::Slide && from.is_some() && channel.instrument.is_some();
        if voice.cut > 0 && !bends {
            for (index, other) in song.channels.iter().enumerate() {
                if other.voice.cut_by == voice.cut {
                    self.silence(index as u32, note.offset);
                }
            }
        }
        if voice.mono && !bends {
            self.silence(note.channel, note.offset);
        }
        self.rules
            .tap(note.channel, note.key, note.velocity, note.length);
        if let Some(last) = self.rules.last_key.get_mut(note.channel as usize) {
            *last = Some(note.key);
        }
        if let Some(slot) = channel.instrument {
            // Instruments glide themselves; the event says from where.
            let glide = match (note.glide, from) {
                (Glide::Slide, Some(_)) => NoteGlide::Slide {
                    frames: glide_frames,
                },
                (_, Some(from)) => NoteGlide::Portamento {
                    from,
                    frames: glide_frames,
                },
                (_, None) => NoteGlide::Off,
            };
            let held = self.processors.note_on(
                slot,
                note.offset,
                note.key,
                note.velocity,
                note.release,
                note.length,
                glide,
                note.fine_pitch,
                note.owner,
            );
            if held && let Some(key) = note.curve {
                self.processors.attach_curve(key);
            }
            return;
        }
        let Some(buffer) = &channel.sample else {
            return;
        };
        let glide = from.map(|previous| VoiceGlide {
            from: pitch_ratio(previous, note.key),
            frames: glide_frames,
        });
        let step = pitch_ratio(note.key, channel.root_key)
            * cents_ratio(note.fine_pitch)
            * f64::from(buffer.sample_rate)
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
                owner: note.owner,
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
                glide: Glide::Off,
                owner: step.note.owner,
                fine_pitch: 0.0,
                curve: None,
            });
        }
    }
}
