//! A tempo-synced step arpeggiator. It holds the keys being pressed and
//! decides, frame-exactly, when to start and release the notes it plays.

use super::config::*;
use crate::NoteEvent;

/// Patterns, in `ARP_MODES` order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Up,
    Down,
    UpDown,
    Random,
    Chord,
}

impl Mode {
    pub(super) fn from_choice(choice: f64) -> Self {
        match choice as usize {
            1 => Self::Down,
            2 => Self::UpDown,
            3 => Self::Random,
            4 => Self::Chord,
            _ => Self::Up,
        }
    }
}

/// Settings read from the parameters for one block.
#[derive(Clone, Copy)]
pub(super) struct Settings {
    pub mode: Mode,
    /// Step length in beats.
    pub step: f64,
    pub octaves: usize,
    /// Share of the step the note sounds, 0 to 1.
    pub gate: f64,
    /// 0 to 1; delays every second step by up to `ARP_SWING_MAX` of a step.
    pub swing: f64,
}

/// What the arpeggiator needs next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Poll {
    /// Nothing to play.
    Idle,
    /// Release the sounding notes now.
    Release,
    /// Start the next step now.
    Fire,
    /// Nothing happens for this many frames.
    Wait(usize),
}

/// Notes the arpeggiator is sounding, so it can release them.
#[derive(Clone, Copy)]
pub(super) struct Sounding {
    pub notes: [NoteEvent; ARP_MAX_HELD],
    pub len: usize,
}

const NO_NOTE: NoteEvent = NoteEvent {
    key: 0,
    velocity: 0.0,
    channel: 0,
    note_id: None,
    glide: crate::NoteGlide::Off,
    fine_pitch: 0.0,
};

pub(super) struct Arp {
    /// Held keys, sorted by key.
    held: [NoteEvent; ARP_MAX_HELD],
    held_len: usize,
    sounding: Sounding,
    /// Position in beats.
    beats: f64,
    /// Index of the last step fired; `None` fires the current step at once.
    last_step: Option<i64>,
    gate_open: bool,
    sequence: usize,
    random: u32,
}

impl Default for Arp {
    fn default() -> Self {
        Self {
            held: [NO_NOTE; ARP_MAX_HELD],
            held_len: 0,
            sounding: Sounding {
                notes: [NO_NOTE; ARP_MAX_HELD],
                len: 0,
            },
            beats: 0.0,
            last_step: None,
            gate_open: false,
            sequence: 0,
            random: ARP_RANDOM_SEED,
        }
    }
}

impl Arp {
    #[cfg(test)]
    pub(super) fn held(&self) -> usize {
        self.held_len
    }

    /// Follows the song position while the transport plays.
    pub(super) fn sync(&mut self, beats: f64) {
        self.beats = beats;
    }

    pub(super) fn advance(&mut self, beats: f64) {
        self.beats += beats;
    }

    /// Adds a key. The first key of a new chord starts a step at once; when
    /// the transport is stopped the pattern also restarts from its first step.
    pub(super) fn press(&mut self, note: NoteEvent, playing: bool) {
        if self.held_len == 0 {
            self.sequence = 0;
            self.last_step = None;
            if !playing {
                self.beats = 0.0;
            }
        }
        if self.held[..self.held_len]
            .iter()
            .any(|held| held.key == note.key)
        {
            return;
        }
        if self.held_len == ARP_MAX_HELD {
            self.held.copy_within(1.., 0);
            self.held_len -= 1;
        }
        let at = self.held[..self.held_len]
            .iter()
            .position(|held| held.key > note.key)
            .unwrap_or(self.held_len);
        self.held.copy_within(at..self.held_len, at + 1);
        self.held[at] = note;
        self.held_len += 1;
    }

    pub(super) fn lift(&mut self, key: u8) {
        if let Some(at) = self.held[..self.held_len]
            .iter()
            .position(|held| held.key == key)
        {
            self.held.copy_within(at + 1..self.held_len, at);
            self.held_len -= 1;
        }
    }

    /// Forgets held keys and hands back the notes still sounding.
    pub(super) fn clear(&mut self) -> Sounding {
        self.held_len = 0;
        self.last_step = None;
        self.release()
    }

    /// Step index, start and length in beats at `beats`.
    fn locate(beats: f64, settings: &Settings) -> (i64, f64, f64) {
        let pair = 2.0 * settings.step;
        let shift = settings.swing.clamp(0.0, 1.0) * ARP_SWING_MAX * settings.step;
        let index = (beats / pair).floor();
        let start = index * pair;
        let into = beats - start;
        if into < settings.step + shift {
            (2 * index as i64, start, settings.step + shift)
        } else {
            (
                2 * index as i64 + 1,
                start + settings.step + shift,
                settings.step - shift,
            )
        }
    }

    /// What happens next, given `beats_per_frame`.
    pub(super) fn poll(&self, settings: &Settings, beats_per_frame: f64) -> Poll {
        if self.held_len == 0 {
            return if self.sounding.len > 0 {
                Poll::Release
            } else {
                Poll::Idle
            };
        }
        let (step, start, length) = Self::locate(self.beats + ARP_EPSILON, settings);
        if self.last_step != Some(step) {
            return Poll::Fire;
        }
        let gate_end = start + length * settings.gate.clamp(0.0, 1.0);
        let target = if self.gate_open {
            if self.beats + ARP_EPSILON >= gate_end {
                return Poll::Release;
            }
            gate_end
        } else {
            start + length
        };
        let frames = ((target - self.beats) / beats_per_frame.max(f64::MIN_POSITIVE)).ceil();
        Poll::Wait((frames.max(1.0)).min(usize::MAX as f64) as usize)
    }

    /// Hands back the sounding notes for release and marks the gate closed.
    pub(super) fn release(&mut self) -> Sounding {
        let sounding = self.sounding;
        self.sounding.len = 0;
        self.gate_open = false;
        sounding
    }

    /// Starts the current step: returns the notes to release, then records
    /// and returns the notes to start.
    pub(super) fn fire(&mut self, settings: &Settings) -> (Sounding, Sounding) {
        let ended = self.release();
        let (step, _, _) = Self::locate(self.beats + ARP_EPSILON, settings);
        self.last_step = Some(step);
        let count = self.held_len;
        let octaves = settings.octaves.max(1);
        let span = count * octaves;
        let mut started = Sounding {
            notes: [NO_NOTE; ARP_MAX_HELD],
            len: 0,
        };
        if count == 0 {
            return (ended, started);
        }
        let mut push = |note: NoteEvent, octave: usize| {
            let key = usize::from(note.key) + octave * OCTAVE as usize;
            if key <= usize::from(MAX_KEY) && started.len < ARP_MAX_HELD {
                started.notes[started.len] = NoteEvent {
                    key: key as u8,
                    note_id: None,
                    ..note
                };
                started.len += 1;
            }
        };
        match settings.mode {
            Mode::Chord => {
                let octave = self.sequence % octaves;
                for note in &self.held[..count] {
                    push(*note, octave);
                }
            }
            mode => {
                let index = match mode {
                    Mode::Up => self.sequence % span,
                    Mode::Down => span - 1 - self.sequence % span,
                    Mode::UpDown if span > 1 => {
                        let period = 2 * span - 2;
                        let at = self.sequence % period;
                        if at < span { at } else { period - at }
                    }
                    Mode::UpDown => 0,
                    _ => {
                        self.random ^= self.random << 13;
                        self.random ^= self.random >> 17;
                        self.random ^= self.random << 5;
                        self.random as usize % span
                    }
                };
                push(self.held[index % count], index / count);
            }
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.sounding = started;
        self.gate_open = true;
        (ended, started)
    }
}
