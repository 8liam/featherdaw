//! VST3 host constants.

use studio_plugin::ProcessSetup;
use vst3::Steinberg::Vst::ControllerNumbers_::kPitchBend;

/// Environment variable with extra VST3 folders, separated like `PATH`.
pub const PATH_ENV: &str = "VST3_PATH";
/// File and bundle extension of VST3 plugins.
pub const EXTENSION: &str = "vst3";
/// Setup used when a factory is asked for an instance without one.
pub const FALLBACK_SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 1024,
};
/// Class category of audio processors.
pub(crate) const AUDIO_CLASS: &str = "Audio Module Class";
/// Sub-category word marking an instrument.
pub(crate) const INSTRUMENT_CATEGORY: &str = "Instrument";
/// Separator between a class's subcategories, as in `Fx|Delay`.
pub(crate) const SUB_CATEGORY_SEPARATOR: char = '|';
/// Subcategories that name a role or channel layout, not what the plugin is.
pub(crate) const NON_CATEGORY_TAGS: [&str; 7] = [
    "Fx",
    "Instrument",
    "Mono",
    "Stereo",
    "Surround",
    "Ambisonics",
    "Up-Downmix",
];
/// Name of the main editor view.
#[cfg(target_os = "macos")]
pub(crate) const EDITOR_VIEW: &std::ffi::CStr = c"editor";
/// Platform type of macOS editor views.
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM_NSVIEW: &std::ffi::CStr = c"NSView";
/// Magic at the start of a saved state blob.
pub(crate) const BLOB_MAGIC: &[u8; 4] = b"OSV3";
/// Parameter queues available per block, at least; a plugin with more
/// parameters gets one queue per parameter.
pub(crate) const PARAM_QUEUES: usize = 128;
/// Points each parameter queue holds per block.
pub(crate) const QUEUE_POINTS: usize = 64;
/// Note events per block.
pub(crate) const EVENT_CAPACITY: usize = 512;
/// Changes from the plugin's editor waiting for the processor.
pub(crate) const EDIT_QUEUE: usize = 1024;
/// Parameter flags.
pub(crate) const FLAG_READ_ONLY: i32 = 1 << 1;
pub(crate) const FLAG_LIST: i32 = 1 << 3;
pub(crate) const FLAG_HIDDEN: i32 = 1 << 4;
/// Most steps a list parameter can have to get named choices.
pub(crate) const MAX_CHOICES: i32 = 64;
/// Speaker arrangement for stereo.
pub(crate) const STEREO: u64 = 0x3;
/// Event types.
pub(crate) const NOTE_ON: u16 = 0;
pub(crate) const NOTE_OFF: u16 = 1;
pub(crate) const POLY_PRESSURE: u16 = 3;
pub(crate) const NOTE_EXPRESSION_VALUE: u16 = 4;
/// Predefined note expression ids (`kTuningTypeID`, `kBrightnessTypeID`).
pub(crate) const EXPRESSION_TUNING: u32 = 2;
pub(crate) const EXPRESSION_BRIGHTNESS: u32 = 5;
/// Semitones a tuning expression spans, from 0.0 to 1.0 with 0.5 in tune.
pub(crate) const EXPRESSION_TUNING_SPAN: f64 = 240.0;
/// Media types and bus directions.
pub(crate) const MEDIA_AUDIO: i32 = 0;
pub(crate) const MEDIA_EVENT: i32 = 1;
pub(crate) const DIR_INPUT: i32 = 0;
pub(crate) const DIR_OUTPUT: i32 = 1;
/// Process context flags: playing, project time in quarters, tempo, bar
/// position and time signature valid.
pub(crate) const CONTEXT_PLAYING: u32 = 1 << 1;
pub(crate) const CONTEXT_VALID: u32 = (1 << 9) | (1 << 10) | (1 << 11) | (1 << 13);
/// Process context flag `kContTimeValid`: the free-running sample counter is set.
pub(crate) const CONTEXT_CONT_TIME: u32 = 1 << 17;
/// Denominator of the time signature sent to plugins.
pub(crate) const TIME_SIGNATURE_DENOMINATOR: i32 = 4;
/// Process mode and sample size sent to `setupProcessing`.
pub(crate) const PROCESS_REALTIME: i32 = 0;
pub(crate) const SAMPLE_32: i32 = 0;
/// MIDI channels and keys tracked for releasing held notes.
pub(crate) const MIDI_CHANNELS: usize = 16;
pub(crate) const MIDI_KEYS: usize = 128;
/// `IMidiMapping` controller number of pitch bend. 129 fits an `i16`.
pub(crate) const PITCH_BEND_CONTROLLER: i16 = kPitchBend as i16;
/// Event bus whose MIDI mapping is asked for.
pub(crate) const MAPPING_BUS: i32 = 0;
/// Note id that tells the plugin to match by key and channel.
pub(crate) const NO_NOTE_ID: i32 = -1;
