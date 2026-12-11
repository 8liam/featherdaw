//! Standard MIDI File constants.

/// Chunk id of the file header.
pub(crate) const HEADER_ID: &[u8; 4] = b"MThd";
/// Chunk id of a track.
pub(crate) const TRACK_ID: &[u8; 4] = b"MTrk";
/// Byte length of the header chunk body.
pub(crate) const HEADER_LENGTH: u32 = 6;
/// Ticks per quarter note openstudio writes: the project's own PPQ, so
/// export never rounds.
pub const EXPORT_PPQ: u16 = 96;
/// Set in the division word when it holds SMPTE timing instead of PPQ.
pub(crate) const SMPTE_FLAG: u16 = 0x8000;

/// Status nibble of a note-off.
pub(crate) const NOTE_OFF: u8 = 0x80;
/// Status nibble of a note-on.
pub(crate) const NOTE_ON: u8 = 0x90;
/// Status nibble of a program change.
pub(crate) const PROGRAM_CHANGE: u8 = 0xc0;
/// Status nibble of channel aftertouch.
pub(crate) const CHANNEL_PRESSURE: u8 = 0xd0;
/// Mask of the status nibble.
pub(crate) const STATUS_MASK: u8 = 0xf0;
/// Mask of the channel nibble.
pub(crate) const CHANNEL_MASK: u8 = 0x0f;
/// Lowest status byte; data bytes are below it.
pub(crate) const STATUS_BIT: u8 = 0x80;
/// Sysex start.
pub(crate) const SYSEX: u8 = 0xf0;
/// Sysex continuation or escape.
pub(crate) const SYSEX_ESCAPE: u8 = 0xf7;
/// Meta event prefix.
pub(crate) const META: u8 = 0xff;

/// Meta type of a track name.
pub(crate) const META_TRACK_NAME: u8 = 0x03;
/// Meta type of the end of a track.
pub(crate) const META_END_OF_TRACK: u8 = 0x2f;
/// Meta type of a tempo change.
pub(crate) const META_TEMPO: u8 = 0x51;
/// Meta type of a time signature.
pub(crate) const META_TIME_SIGNATURE: u8 = 0x58;
/// Byte length of a tempo meta event.
pub(crate) const TEMPO_LENGTH: usize = 3;
/// Byte length of a time signature meta event.
pub(crate) const TIME_SIGNATURE_LENGTH: usize = 4;
/// MIDI clocks per metronome click written in time signatures.
pub(crate) const CLOCKS_PER_CLICK: u8 = 24;
/// 32nd notes per quarter written in time signatures.
pub(crate) const THIRTY_SECONDS_PER_QUARTER: u8 = 8;

/// Microseconds in a minute, for tempo conversion.
pub(crate) const MICROS_PER_MINUTE: f64 = 60_000_000.0;
/// Highest MIDI data value.
pub(crate) const DATA_MAX: u8 = 127;
/// Number of MIDI channels.
pub(crate) const CHANNELS: u8 = 16;
/// Seven payload bits per variable-length quantity byte.
pub(crate) const VLQ_BITS: u32 = 7;
/// Continuation bit of a variable-length quantity byte.
pub(crate) const VLQ_MORE: u8 = 0x80;
/// Payload bits of a variable-length quantity byte.
pub(crate) const VLQ_MASK: u8 = 0x7f;
/// Most bytes in a variable-length quantity.
pub(crate) const VLQ_MAX_BYTES: usize = 4;
/// Largest value a variable-length quantity holds.
pub(crate) const VLQ_MAX: u32 = 0x0fff_ffff;
/// Name of the tempo track openstudio writes.
pub(crate) const TEMPO_TRACK_NAME: &str = "Tempo";
/// Extensions of Standard MIDI Files, lower case.
pub const MIDI_FILE_EXTENSIONS: [&str; 2] = ["mid", "midi"];
/// Name of imported parts without a track name.
pub const UNNAMED_PART: &str = "MIDI";
/// How long the score log keeps played notes, as FL's score logger.
pub const SCORE_LOG_KEEP: std::time::Duration = std::time::Duration::from_secs(30 * 60);
/// Most presses and releases the score log keeps.
pub const SCORE_LOG_MAX_EVENTS: usize = 100_000;
/// Tempo of a MIDI file without a tempo event.
pub(crate) const DEFAULT_BPM: f64 = 120.0;
