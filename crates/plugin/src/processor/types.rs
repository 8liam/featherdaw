//! The `Processor` trait and its block, event and setup types.

use std::time::Instant;

use crate::config::{
    CENTS_PER_SEMITONE, CHANNELS, MIDI_DATA_BITS, MIDI_DATA_MASK, MIDI_PITCH_BEND_CENTER,
    MIDI_PITCH_BEND_MAX, SECONDS_PER_MINUTE,
};
use crate::param::ParamId;

/// Fixed facts a processor is prepared for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessSetup {
    /// Frames per second, at least `config::MIN_SAMPLE_RATE`.
    pub sample_rate: u32,
    /// Most frames in one `process` call.
    pub max_block_frames: usize,
}

/// Song position at the start of a block.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TransportInfo {
    /// Whether the song is playing.
    pub playing: bool,
    /// Tempo in beats per minute.
    pub tempo: f64,
    /// Position in quarter notes from the song or pattern start.
    pub position_beats: f64,
    /// Beats in a bar.
    pub beats_per_bar: u8,
}

impl TransportInfo {
    /// The transport as audio that arrives `frames` late hears it. Just after
    /// the song starts or loops the position can be below zero.
    pub fn behind(self, frames: usize, sample_rate: u32) -> Self {
        if !self.playing || sample_rate == 0 {
            return self;
        }
        let seconds = frames as f64 / f64::from(sample_rate);
        Self {
            position_beats: self.position_beats - seconds * self.tempo / SECONDS_PER_MINUTE,
            ..self
        }
    }

    /// The position in seconds from the start, at the current tempo. It
    /// follows stops, seeks and loop wraps. With tempo automation the
    /// current tempo is assumed for the whole song, so it is approximate.
    pub fn position_seconds(&self) -> f64 {
        if self.tempo > 0.0 {
            self.position_beats * SECONDS_PER_MINUTE / self.tempo
        } else {
            0.0
        }
    }

    /// `position_seconds` in frames at `sample_rate`.
    pub fn position_samples(&self, sample_rate: u32) -> i64 {
        (self.position_seconds() * f64::from(sample_rate)).round() as i64
    }
}

/// A MIDI pitch bend's two data bytes as -1.0 to 1.0, centered at 0.0.
pub fn pitch_bend_from_midi(lsb: u8, msb: u8) -> f32 {
    let value =
        (u16::from(msb) & MIDI_DATA_MASK) << MIDI_DATA_BITS | u16::from(lsb) & MIDI_DATA_MASK;
    let offset = f32::from(value) - f32::from(MIDI_PITCH_BEND_CENTER);
    let span = if offset < 0.0 {
        f32::from(MIDI_PITCH_BEND_CENTER)
    } else {
        f32::from(MIDI_PITCH_BEND_MAX - MIDI_PITCH_BEND_CENTER)
    };
    (offset / span).clamp(-1.0, 1.0)
}

/// A -1.0 to 1.0 bend as MIDI pitch bend data bytes, least significant first.
pub fn pitch_bend_to_midi(value: f32) -> [u8; 2] {
    let value = value.clamp(-1.0, 1.0);
    let center = f32::from(MIDI_PITCH_BEND_CENTER);
    let span = if value < 0.0 {
        center
    } else {
        f32::from(MIDI_PITCH_BEND_MAX - MIDI_PITCH_BEND_CENTER)
    };
    let raw = (center + value * span).round() as u16;
    [
        (raw & MIDI_DATA_MASK) as u8,
        (raw >> MIDI_DATA_BITS & MIDI_DATA_MASK) as u8,
    ]
}

/// A note start or end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    /// MIDI key, 0 to 127.
    pub key: u8,
    /// 0.0 to 1.0. Release velocity for a note off.
    pub velocity: f32,
    /// MIDI channel, 0 to 15. The engine sends 0.
    pub channel: u8,
    /// Host id that pairs a note on with its note off, when the host has one.
    pub note_id: Option<u32>,
    /// How a note on moves in pitch: FL's Porta and Slide note flags. Plain
    /// for note offs and for hosted plugins, which ignore it.
    pub glide: NoteGlide,
    /// Detune of this note alone in cents, FL's note fine pitch. 0.0 for
    /// note offs and live notes. Hosted CLAP and VST3 plugins get it as the
    /// note's tuning; Audio Units and MIDI-only CLAP plugins ignore it.
    pub fine_pitch: f32,
}

impl NoteEvent {
    /// The pitch the note sounds at, in fractional MIDI keys: its key plus
    /// its fine pitch.
    pub fn pitch(&self) -> f64 {
        f64::from(self.key) + f64::from(self.fine_pitch) / CENTS_PER_SEMITONE
    }
}

/// What a note expression changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExpressionKind {
    /// Pitch bend of the note alone, in semitones.
    Bend,
    /// Key pressure, 0.0 (none) to 1.0.
    Pressure,
    /// Timbre or brightness (MPE slide, CC74), 0.0 to 1.0; 0.5 is neutral.
    Timbre,
}

impl ExpressionKind {
    /// Every kind.
    pub const ALL: [Self; 3] = [Self::Bend, Self::Pressure, Self::Timbre];

    /// The value that leaves a note as it is.
    pub const fn neutral(self) -> f32 {
        match self {
            Self::Bend | Self::Pressure => 0.0,
            Self::Timbre => 0.5,
        }
    }
}

/// A change to one sounding note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionEvent {
    /// The key the note started with.
    pub key: u8,
    /// MIDI channel the note started on.
    pub channel: u8,
    /// Host id of the note, when the host has one.
    pub note_id: Option<u32>,
    /// What changes.
    pub kind: ExpressionKind,
    /// New value, in the kind's unit.
    pub value: f32,
}

impl NoteExpressionEvent {
    /// Whether this is for the note `start` began.
    pub fn is_for(&self, start: &NoteEvent) -> bool {
        match self.note_id {
            Some(id) => start.note_id == Some(id),
            None => start.channel == self.channel && start.key == self.key,
        }
    }
}

/// The pitch move of a note on, from the note's Porta or Slide flag. The
/// host works out where the glide starts, since it knows the channel's
/// previous note.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NoteGlide {
    /// A plain note.
    #[default]
    Off,
    /// A new voice that starts at `from` and glides to the note's key over
    /// `frames`.
    Portamento {
        /// Key the pitch starts at: the channel's previous note.
        from: u8,
        /// Glide length in frames.
        frames: u32,
    },
    /// No new voice: the newest sounding note bends to this key over
    /// `frames` and keeps its own note off. With nothing sounding it plays
    /// as a plain note.
    Slide {
        /// Glide length in frames.
        frames: u32,
    },
}

/// What happens at an event's offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventKind {
    /// Start a note.
    NoteOn(NoteEvent),
    /// Release a note started with the same key and channel (or note id).
    NoteOff(NoteEvent),
    /// Release every note, for stop and panic.
    AllNotesOff,
    /// Bend the pitch of every note on a channel from this frame on.
    PitchBend {
        /// MIDI channel, 0 to 15. The engine sends 0.
        channel: u8,
        /// -1.0 (full down) to 1.0 (full up); 0.0 is centered.
        value: f32,
    },
    /// Bend one note or change its pressure or timbre from this frame on. A
    /// note starts neutral. Instruments without per-note expression ignore
    /// it.
    NoteExpression(NoteExpressionEvent),
    /// Set a parameter to a plain value from this frame on.
    Param {
        /// Which parameter.
        id: ParamId,
        /// Plain value inside the descriptor's range.
        value: f64,
    },
}

/// Something that happens at a frame inside the current block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    /// Frame from the start of the block, below `ProcessBlock::frames`.
    pub offset: u32,
    /// What happens.
    pub kind: EventKind,
}

/// A fixed-capacity, offset-sorted list of events. It never grows, so pushing
/// on the audio thread does not allocate; events beyond the capacity are dropped.
#[derive(Debug, Clone)]
pub struct EventList {
    pub(super) events: Vec<Event>,
    pub(super) dropped: u64,
}

/// One block of audio and the events inside it. Buffers are planar: one slice
/// per channel, each `frames` long. Instruments see silent inputs.
pub struct ProcessBlock<'a> {
    /// Frames to process, at most `ProcessSetup::max_block_frames`.
    pub frames: usize,
    /// Input channels.
    pub inputs: [&'a [f32]; CHANNELS],
    /// Output channels. The processor writes every frame.
    pub outputs: [&'a mut [f32]; CHANNELS],
    /// The sidechain input (key signal), `frames` long per channel, when
    /// the processor declares one with `Processor::sidechain_input` and its
    /// mixer track receives a sidechain send. `None` otherwise.
    pub sidechain: Option<[&'a [f32]; CHANNELS]>,
    /// Sorted by offset. Equal offsets keep the order they were sent in.
    pub events: &'a [Event],
    /// Song position at frame 0.
    pub transport: TransportInfo,
}

/// The audio-thread half of an instrument or effect.
///
/// Threads: a host creates the processor and calls `prepare` and `set_param`
/// on the UI thread, then moves it to the audio thread. From then on only
/// `process`, `reset`, `set_param` and `latency` are called, all from the audio
/// thread, until the processor is handed back to the UI thread to be dropped.
///
/// Realtime safety: `process`, `reset` and `set_param` must not allocate, lock,
/// block or do IO when `realtime_safe` returns true (every built-in). A
/// processor that cannot promise this (most hosted plugins) returns false, and
/// the engine runs its calls inside an allocation permit.
pub trait Processor: Send {
    /// Allocates buffers for `setup`. Called on the UI thread before the first
    /// `process`, and never on the audio thread.
    fn prepare(&mut self, setup: &ProcessSetup);

    /// Clears voices, delay lines and filter memory without touching parameters.
    fn reset(&mut self);

    /// Renders one block. Instruments overwrite the outputs; effects read the
    /// inputs and write the outputs. Apply events at their offsets.
    fn process(&mut self, block: &mut ProcessBlock<'_>);

    /// Sets a parameter outside `process`, as a `Param` event at offset 0 would.
    fn set_param(&mut self, id: ParamId, value: f64);

    /// Frames of delay the processor adds, for delay compensation.
    fn latency(&self) -> u32 {
        0
    }

    /// Whether the latency moved for another reason than a parameter change
    /// since the last call. The host asks after `process`.
    fn take_latency_change(&mut self) -> bool {
        false
    }

    /// The notes an instrument sends on, after `process`: a host that
    /// forwards the channel's notes to a mixer track forwards these instead.
    /// `None` sends the notes the instrument received.
    fn note_output(&self) -> Option<&[Event]> {
        None
    }

    /// Whether the processor has a sidechain input bus. The host fills
    /// `ProcessBlock::sidechain` only for processors that return true.
    fn sidechain_input(&self) -> bool {
        false
    }

    /// Whether an effect reads note events, such as a pitch corrector that
    /// follows MIDI target notes. The host forwards the notes of a channel
    /// routed to the effect's mixer track only to effects that return true.
    /// Instruments always get their notes and ignore this.
    fn accepts_notes(&self) -> bool {
        false
    }

    /// Tells the processor when the host needs the next block. Called on the
    /// audio thread before `process`. Only a processor that waits for another
    /// process uses it: it gives up at `deadline`, plays silence and returns
    /// true from `missed_deadline`.
    fn set_deadline(&mut self, deadline: Instant) {
        let _ = deadline;
    }

    /// Whether the last block was silent because it came too late. The host
    /// counts it as an xrun.
    fn missed_deadline(&self) -> bool {
        false
    }

    /// Tells the processor it renders to a file, so a block may take as long
    /// as it needs. Called on the UI thread before the first `process`.
    fn set_offline(&mut self) {}

    /// Whether `process`, `reset` and `set_param` never allocate.
    fn realtime_safe(&self) -> bool {
        true
    }
}
