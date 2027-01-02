//! Limits shared by processors and hosts.

/// Lowest sample rate built-ins are made for. Below it their filter ranges
/// fold over, so hosts prepare processors at this rate or higher.
pub const MIN_SAMPLE_RATE: u32 = 8_000;
/// Audio channels of every processor bus. Processors are stereo in and out.
pub const CHANNELS: usize = 2;
/// Harmony voices of the built-in vocal harmonizer.
pub const HARMONY_VOICES: usize = 4;
/// Most gain meters a processor reports in one `Readout::Gain`.
pub const MAX_GAIN_METERS: usize = 5;
/// Events a host queues for one processor in one block. Later events are dropped.
pub const MAX_EVENTS_PER_BLOCK: usize = 512;
/// Part of an audio callback's time that has passed when a processor must stop
/// waiting for another process. The rest is for the processors after it.
pub const DEADLINE_SHARE: f64 = 0.7;
/// Seconds in a minute, for converting beats at a tempo to time.
pub const SECONDS_PER_MINUTE: f64 = 60.0;
/// Cents in a semitone, for a note's fine pitch.
pub const CENTS_PER_SEMITONE: f64 = 100.0;
/// Largest MIDI key.
pub const MIDI_KEY_MAX: u8 = 127;
/// Semitones a full pitch bend moves built-in instruments, each way.
pub const PITCH_BEND_RANGE_SEMITONES: f64 = 2.0;
/// Status byte of a MIDI pitch bend on channel 0.
pub const MIDI_PITCH_BEND: u8 = 0xE0;
/// 14-bit MIDI pitch bend value of the centered wheel.
pub const MIDI_PITCH_BEND_CENTER: u16 = 8_192;
/// Largest 14-bit MIDI pitch bend value.
pub const MIDI_PITCH_BEND_MAX: u16 = 16_383;
/// Bits in each of the two 7-bit halves of a MIDI pitch bend.
pub const MIDI_DATA_BITS: u32 = 7;
/// Mask of one 7-bit MIDI data byte.
pub const MIDI_DATA_MASK: u16 = 0x7F;
/// Prefix of the ids of built-in processors. Saved in every project and preset,
/// so it keeps the app's first name.
pub const BUILTIN_PREFIX: &str = "openstudio.";
/// Parameter lists a registry remembers.
pub const PARAM_LISTS_KEPT: usize = 256;
/// Most saved state the remembered lists hold on to, since a hosted plugin's
/// state can take megabytes.
pub const PARAM_LIST_STATE_BYTES: usize = 32 * 1024 * 1024;
/// Prefix reserved for CLAP plugins, followed by the CLAP plugin id.
pub const CLAP_PREFIX: &str = "clap:";
/// Prefix reserved for VST3 plugins, followed by the class id in hex.
pub const VST3_PREFIX: &str = "vst3:";
/// Prefix reserved for Audio Units, followed by type, subtype and manufacturer.
pub const AU_PREFIX: &str = "au:";
