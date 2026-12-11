//! Audio Unit host constants.

use studio_plugin::ProcessSetup;

/// Component type of effects, `aufx`.
pub(crate) const TYPE_EFFECT: u32 = u32::from_be_bytes(*b"aufx");
/// Component type of instruments, `aumu`.
pub(crate) const TYPE_INSTRUMENT: u32 = u32::from_be_bytes(*b"aumu");
/// Component type of effects that also take notes, `aumf`. Hosted as effects.
pub(crate) const TYPE_MUSIC_EFFECT: u32 = u32::from_be_bytes(*b"aumf");
/// Category shown for each listed type; the system gives no finer one.
pub(crate) const TYPE_CATEGORIES: [(u32, &str); 3] = [
    (TYPE_INSTRUMENT, "Instrument"),
    (TYPE_EFFECT, "Effect"),
    (TYPE_MUSIC_EFFECT, "Music effect"),
];
/// Types listed by a scan.
pub(crate) const LISTED_TYPES: [u32; 3] = [TYPE_INSTRUMENT, TYPE_EFFECT, TYPE_MUSIC_EFFECT];
/// Setup used when a factory is asked for an instance without one.
pub(crate) const FALLBACK_SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 1024,
};
/// Separator between the four-character codes of an id.
pub(crate) const CODE_SEPARATOR: char = ':';
/// Marks a code written as hex because it is not printable.
pub(crate) const HEX_PREFIX: &str = "0x";
/// Between maker and name in a component name.
pub(crate) const NAME_SEPARATOR: &str = ": ";
/// MIDI status bytes.
pub(crate) const MIDI_NOTE_OFF: u32 = 0x80;
pub(crate) const MIDI_NOTE_ON: u32 = 0x90;
pub(crate) const MIDI_CONTROL_CHANGE: u32 = 0xB0;
/// MIDI controller "all notes off".
pub(crate) const MIDI_ALL_NOTES_OFF: u32 = 123;
/// Largest MIDI data byte.
pub(crate) const MIDI_DATA_MAX: f32 = 127.0;
/// Seconds between parameter notifications the listener groups together.
pub(crate) const LISTENER_INTERVAL: f32 = 0.02;
/// `AudioUnitParameterUnit` values the host shows with a unit.
pub(crate) const UNIT_INDEXED: u32 = 1;
pub(crate) const UNIT_BOOLEAN: u32 = 2;
pub(crate) const UNIT_HERTZ: u32 = 8;
pub(crate) const UNIT_SEMITONES: u32 = 10;
pub(crate) const UNIT_DECIBELS: u32 = 13;
pub(crate) const UNIT_MILLISECONDS: u32 = 24;
/// Parameter flag: shown on a logarithmic scale.
pub(crate) const FLAG_LOGARITHMIC: u32 = 1 << 18;
/// Parameter flag: readable.
pub(crate) const FLAG_READABLE: u32 = 1 << 30;
/// Parameter flag: writable.
pub(crate) const FLAG_WRITABLE: u32 = 1 << 31;
/// Tempo reported to a unit before the first block, in beats per minute.
pub(crate) const DEFAULT_TEMPO: f64 = 120.0;
/// Beats per bar reported before the first block.
pub(crate) const DEFAULT_BEATS_PER_BAR: u32 = 4;
/// The app counts beats in quarter notes.
pub(crate) const TIME_SIGNATURE_DENOMINATOR: u32 = 4;
