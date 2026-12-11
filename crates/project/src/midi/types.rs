//! Standard MIDI File types: the raw file and the song it holds.

use studio_core::{Bpm, Tick, TimeSignature};

/// Layout of a Standard MIDI File.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiFormat {
    /// One track holding every channel.
    Single,
    /// Several tracks played together; the first usually holds the tempo map.
    Multi,
}

/// One event in a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiEvent {
    /// A key pressed. Velocity 0 is read as a note-off.
    NoteOn {
        /// MIDI channel, 0 to 15.
        channel: u8,
        /// MIDI key.
        key: u8,
        /// 1 to 127.
        velocity: u8,
    },
    /// A key released.
    NoteOff {
        /// MIDI channel, 0 to 15.
        channel: u8,
        /// MIDI key.
        key: u8,
    },
    /// Tempo change in microseconds per quarter note.
    Tempo(u32),
    /// Time signature: numerator and the power of two of the denominator.
    TimeSignature {
        /// Beats per bar.
        numerator: u8,
        /// Beat unit as a power of two, 2 for quarter notes.
        denominator_power: u8,
    },
    /// Name of the track.
    TrackName(String),
    /// Any other event, kept only for its position.
    Other,
}

/// One event at an absolute position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedEvent {
    /// Ticks from the start of the track, in the file's PPQ.
    pub tick: u64,
    /// What happens.
    pub event: MidiEvent,
}

/// A parsed or to-be-written MIDI file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFile {
    /// File layout.
    pub format: MidiFormat,
    /// Ticks per quarter note.
    pub ppq: u16,
    /// Events of each track, sorted by tick.
    pub tracks: Vec<Vec<TimedEvent>>,
}

/// A note in project ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiNote {
    /// Start from the song or pattern start.
    pub start: Tick,
    /// Duration, at least one tick.
    pub length: Tick,
    /// MIDI key.
    pub key: u8,
    /// 0.0 to 1.0.
    pub velocity: f32,
}

/// The notes of one instrument: a track, or one MIDI channel of a type 0 file.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiPart {
    /// Track name, or a generated one.
    pub name: String,
    /// MIDI channel the notes play on, 0 to 15.
    pub channel: u8,
    /// Sorted by start, then key.
    pub notes: Vec<MidiNote>,
}

/// A MIDI file in project terms: 96 ticks per quarter note.
#[derive(Debug, Clone, PartialEq)]
pub struct MidiSong {
    /// Tempo changes sorted by position. The first one is the song tempo;
    /// empty means the MIDI default of 120 BPM.
    pub tempos: Vec<(Tick, Bpm)>,
    /// The first time signature, if the file has one.
    pub time_signature: Option<TimeSignature>,
    /// Parts with at least one note.
    pub parts: Vec<MidiPart>,
}

impl MidiSong {
    /// The tempo at the start of the song.
    pub fn tempo(&self) -> Bpm {
        self.tempos
            .first()
            .map_or(Bpm(super::config::DEFAULT_BPM), |&(_, bpm)| bpm)
    }

    /// Notes in every part.
    pub fn note_count(&self) -> usize {
        self.parts.iter().map(|part| part.notes.len()).sum()
    }
}

/// Why a MIDI file could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MidiError {
    /// The file ends inside a chunk or event.
    #[error("the file ends early")]
    Truncated,
    /// The file does not start with an `MThd` header.
    #[error("not a Standard MIDI File")]
    NotMidi,
    /// Format 2 or an unknown format.
    #[error("MIDI format {0} is not supported")]
    UnsupportedFormat(u16),
    /// SMPTE time division.
    #[error("SMPTE timing is not supported")]
    Smpte,
    /// A data byte came where a status byte was needed.
    #[error("a data byte has no status")]
    NoStatus,
    /// A variable-length number is longer than four bytes.
    #[error("a length field is too long")]
    BadLength,
    /// The file holds no notes.
    #[error("the file has no notes")]
    NoNotes,
}
