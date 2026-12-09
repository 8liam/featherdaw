//! Limits shared by processors and hosts.

/// Audio channels of every processor bus. Processors are stereo in and out.
pub const CHANNELS: usize = 2;
/// Events a host queues for one processor in one block. Later events are dropped.
pub const MAX_EVENTS_PER_BLOCK: usize = 512;
/// Seconds in a minute, for converting beats at a tempo to time.
pub const SECONDS_PER_MINUTE: f64 = 60.0;
/// Largest MIDI key.
pub const MIDI_KEY_MAX: u8 = 127;
/// Prefix of the ids of built-in processors.
pub const BUILTIN_PREFIX: &str = "openstudio.";
/// Prefix reserved for CLAP plugins, followed by the CLAP plugin id.
pub const CLAP_PREFIX: &str = "clap:";
/// Prefix reserved for VST3 plugins, followed by the class id in hex.
pub const VST3_PREFIX: &str = "vst3:";
/// Prefix reserved for Audio Units, followed by type, subtype and manufacturer.
pub const AU_PREFIX: &str = "au:";
