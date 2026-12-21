//! CLAP host constants.

use studio_plugin::ProcessSetup;

/// Environment variable with extra CLAP folders, separated like `PATH`.
pub const PATH_ENV: &str = "CLAP_PATH";
/// File and bundle extension of CLAP plugins.
pub const EXTENSION: &str = "clap";
/// Setup used when a factory is asked for an instance without one.
pub const FALLBACK_SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 1024,
};
/// CLAP feature naming an instrument.
pub(crate) const FEATURE_INSTRUMENT: &str = "instrument";
/// CLAP feature naming an audio effect.
pub(crate) const FEATURE_EFFECT: &str = "audio-effect";
/// CLAP feature naming an analyzer, hosted as an effect.
pub(crate) const FEATURE_ANALYZER: &str = "analyzer";
/// Features that name a role or channel layout, not what the plugin is.
pub(crate) const NON_CATEGORY_FEATURES: [&str; 8] = [
    "instrument",
    "audio-effect",
    "note-effect",
    "note-detector",
    "mono",
    "stereo",
    "surround",
    "ambisonic",
];
/// Events a block can hold on top of the saved values sent with the first
/// block. Further input events are dropped so the buffer never grows.
pub(crate) const EVENT_CAPACITY: usize = 1024;
/// Largest number of steps an enum parameter can have to get named choices.
pub(crate) const MAX_CHOICES: f64 = 64.0;
/// Bytes of value text a plugin can write.
pub(crate) const VALUE_TEXT_LEN: usize = 128;
/// Port index notes are sent to.
pub(crate) const NOTE_PORT: u16 = 0;
/// Denominator of the time signature sent to plugins.
pub(crate) const TIME_SIGNATURE_DENOMINATOR: u16 = 4;
/// MIDI status bytes.
pub(crate) const MIDI_NOTE_OFF: u8 = 0x80;
pub(crate) const MIDI_NOTE_ON: u8 = 0x90;
pub(crate) const MIDI_CONTROL_CHANGE: u8 = 0xB0;
/// MIDI controller "all notes off".
pub(crate) const MIDI_ALL_NOTES_OFF: u8 = 123;
/// MIDI channels and keys, the size of the held-note fine pitch table.
pub(crate) const MIDI_CHANNELS: usize = 16;
pub(crate) const MIDI_KEYS: usize = 128;
/// Largest MIDI data byte.
pub(crate) const MIDI_DATA_MAX: f32 = 127.0;
