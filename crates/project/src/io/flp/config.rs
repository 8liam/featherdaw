//! FL Studio project file constants: chunk ids, event ids and value scales.
//!
//! Event ids follow PyFLP (github.com/demberto/PyFLP) and were checked
//! against a project saved by FL Studio 9.

/// Extension of FL Studio project files.
pub const FLP_EXTENSION: &str = "flp";

/// Chunk id of the file header.
pub(crate) const HEADER_ID: &[u8; 4] = b"FLhd";
/// Chunk id of the event data.
pub(crate) const DATA_ID: &[u8; 4] = b"FLdt";
/// Bytes of the header body that hold format, channel count and PPQ.
pub(crate) const HEADER_MIN_LENGTH: usize = 6;
/// Most bytes a variable-length size takes: five groups of seven bits.
pub(crate) const VARINT_MAX_BYTES: u32 = 5;

/// First event id with a two-byte payload.
pub(crate) const WORD: u8 = 64;
/// First event id with a four-byte payload.
pub(crate) const DWORD: u8 = 128;
/// First event id with a variable-length payload.
pub(crate) const TEXT: u8 = 192;

// One-byte events.
pub(crate) const CHANNEL_ENABLED: u8 = 0;
pub(crate) const TIME_SIGNATURE_NUMERATOR: u8 = 17;
pub(crate) const TIME_SIGNATURE_BEAT: u8 = 18;
pub(crate) const CHANNEL_TYPE: u8 = 21;
pub(crate) const CHANNEL_ROUTED_TO: u8 = 22;

// Two-byte events.
pub(crate) const CHANNEL_NEW: u8 = WORD;
pub(crate) const PATTERN_NEW: u8 = WORD + 1;
pub(crate) const TEMPO_COARSE: u8 = WORD + 2;
pub(crate) const CHANNEL_VOLUME_WORD: u8 = WORD + 8;
pub(crate) const CHANNEL_PAN_WORD: u8 = WORD + 9;
/// A step-sequencer step of the current channel in the current pattern.
pub(crate) const STEP_DOT: u8 = WORD + 27;
pub(crate) const TEMPO_FINE: u8 = WORD + 29;
pub(crate) const LAYER_CHILD: u8 = WORD + 30;
pub(crate) const SLOT_INDEX: u8 = WORD + 34;
pub(crate) const ARRANGEMENT_NEW: u8 = WORD + 35;

// Four-byte events.
pub(crate) const PLUGIN_COLOR: u8 = DWORD;
pub(crate) const CHANNEL_ROOT_NOTE: u8 = DWORD + 7;
pub(crate) const INSERT_OUTPUT: u8 = DWORD + 19;
pub(crate) const INSERT_COLOR: u8 = DWORD + 21;
pub(crate) const PATTERN_COLOR: u8 = DWORD + 22;
pub(crate) const INSERT_INPUT: u8 = DWORD + 26;
pub(crate) const TEMPO: u8 = DWORD + 28;

// Text and data events.
pub(crate) const CHANNEL_NAME_OLD: u8 = TEXT;
pub(crate) const PATTERN_NAME: u8 = TEXT + 1;
pub(crate) const PROJECT_TITLE: u8 = TEXT + 2;
pub(crate) const PROJECT_COMMENTS: u8 = TEXT + 3;
pub(crate) const SAMPLE_PATH: u8 = TEXT + 4;
pub(crate) const FL_VERSION: u8 = TEXT + 7;
pub(crate) const PLUGIN_INTERNAL_NAME: u8 = TEXT + 9;
pub(crate) const PLUGIN_NAME: u8 = TEXT + 11;
pub(crate) const INSERT_NAME: u8 = TEXT + 12;
pub(crate) const PROJECT_GENRE: u8 = TEXT + 14;
pub(crate) const PROJECT_ARTISTS: u8 = TEXT + 15;
pub(crate) const PLUGIN_WRAPPER: u8 = TEXT + 20;
pub(crate) const CHANNEL_LEVELS: u8 = TEXT + 27;
pub(crate) const PATTERN_NOTES: u8 = TEXT + 32;
pub(crate) const MIXER_PARAMS: u8 = TEXT + 33;
pub(crate) const PLAYLIST_ITEMS: u8 = TEXT + 41;
pub(crate) const INSERT_ROUTING: u8 = TEXT + 43;
pub(crate) const INSERT_FLAGS: u8 = TEXT + 44;
pub(crate) const PROJECT_TIMESTAMP: u8 = TEXT + 45;
pub(crate) const TRACK_DATA: u8 = TEXT + 46;
pub(crate) const TRACK_NAME: u8 = TEXT + 47;

/// FL versions from this one store text as UTF-16LE.
pub(crate) const UNICODE_VERSION: (u32, u32) = (11, 5);
/// FL versions from this one have 500 playlist tracks; older have 199.
pub(crate) const WIDE_PLAYLIST_VERSION: (u32, u32, u32) = (12, 9, 1);
/// Highest reversed track index with 500 tracks.
pub(crate) const WIDE_PLAYLIST_LAST: u16 = 499;
/// Highest reversed track index with 199 tracks.
pub(crate) const NARROW_PLAYLIST_LAST: u16 = 198;
/// FL 9 pattern blocks store their row as this minus the pattern number.
pub(crate) const BLOCK_ROW_BASE: u16 = 999;

/// Channel type of the built-in Sampler.
pub(crate) const TYPE_SAMPLER: u8 = 0;
/// Channel type of a Layer.
pub(crate) const TYPE_LAYER: u8 = 3;
/// Channel type of an automation clip.
pub(crate) const TYPE_AUTOMATION: u8 = 5;

/// Bytes of one note in a pattern's note list.
pub(crate) const NOTE_SIZE: usize = 24;
/// Bytes of one playlist item before FL 21.
pub(crate) const PLAYLIST_ITEM_SIZE: usize = 32;
/// Bytes of one playlist item from FL 21.
pub(crate) const PLAYLIST_ITEM_SIZE_WIDE: usize = 60;
/// Bytes of one mixer parameter record.
pub(crate) const MIXER_PARAM_SIZE: usize = 12;
/// Byte offset of the FL 9 slot index inside a plugin wrapper event.
pub(crate) const WRAPPER_SLOT_OFFSET: usize = 4;

/// Note flag of a slide note.
pub(crate) const NOTE_FLAG_SLIDE: u16 = 0x0008;
/// Playlist item flag of a muted clip.
pub(crate) const ITEM_FLAG_MUTED: u16 = 0x2000;

// Mixer parameter ids.
pub(crate) const PARAM_SLOT_ENABLED: u8 = 0;
pub(crate) const PARAM_SLOT_MIX: u8 = 1;
pub(crate) const PARAM_ROUTE_FIRST: u8 = 64;
pub(crate) const PARAM_ROUTE_LAST: u8 = 191;
pub(crate) const PARAM_VOLUME: u8 = 192;
pub(crate) const PARAM_PAN: u8 = 193;
/// Bits of a mixer parameter's target word that hold the slot.
pub(crate) const PARAM_SLOT_MASK: u16 = 0x3f;
/// Shift of the insert inside a mixer parameter's target word.
pub(crate) const PARAM_INSERT_SHIFT: u16 = 6;
/// Bits of the shifted target word that hold the insert.
pub(crate) const PARAM_INSERT_MASK: u16 = 0x7f;

/// Channel volume FL saves for FeatherDAW's unity channel gain.
pub(crate) const CHANNEL_VOLUME_UNITY: f32 = 10_000.0;
/// Centre of FL's channel pan, which runs 0 to twice this.
pub(crate) const CHANNEL_PAN_CENTRE: f32 = 6_400.0;
/// Mixer fader value of 0 dB.
pub(crate) const MIXER_VOLUME_UNITY: f32 = 12_800.0;
/// Exponent of FL's fader curve. It puts FL's top (16000) near +5.8 dB,
/// close to FL's own +5.6 dB.
pub(crate) const MIXER_VOLUME_EXPONENT: i32 = 3;
/// Full scale of FL's mixer pan, either side of zero.
pub(crate) const MIXER_PAN_RANGE: f32 = 6_400.0;
/// Full scale of an effect slot's mix and of a send level.
pub(crate) const MIXER_LEVEL_FULL: f32 = 12_800.0;
/// Full scale of note velocity and release.
pub(crate) const NOTE_LEVEL_FULL: f32 = 128.0;
/// Centre of note pan, which runs 0 to twice this.
pub(crate) const NOTE_PAN_CENTRE: f32 = 64.0;
/// Centre of note modulation X and Y.
pub(crate) const NOTE_MOD_CENTRE: u8 = 128;
/// Top of note modulation X and Y.
pub(crate) const NOTE_MOD_MAX: u8 = 255;
/// Fine pitch of a note that is not detuned.
pub(crate) const NOTE_FINE_PITCH_CENTRE: u8 = 120;
/// Velocity of a step-sequencer step, of `NOTE_LEVEL_FULL`.
pub(crate) const STEP_VELOCITY: f32 = 100.0;
/// Bits of a step event that hold the step number.
pub(crate) const STEP_MASK: u16 = 0xff;

/// Days from the Delphi date epoch (1899-12-30) to the Unix epoch.
pub(crate) const DELPHI_UNIX_EPOCH_DAYS: f64 = 25_569.0;
/// Seconds in a day.
pub(crate) const SECONDS_PER_DAY: f64 = 86_400.0;

/// Prefix of the processor id kept for an FL plugin FeatherDAW cannot
/// play. The host reports it as not installed and leaves it silent.
pub const PLACEHOLDER_PREFIX: &str = "flp:";

/// Name FL uses for VST and other wrapped plugins; the slot's own name says
/// which plugin it is.
pub(crate) const WRAPPER_NAME: &str = "Fruity Wrapper";

/// FL generators and the built-in instrument that stands in for each.
/// Names are compared without case.
pub(crate) const GENERATOR_MAP: &[(&str, &str)] = &[
    ("3x Osc", studio_plugin::builtin::TRIOSC_ID),
    ("Sytrus", studio_plugin::builtin::HEXFM_ID),
    ("Toxic Biohazard", studio_plugin::builtin::FM_ID),
    ("Fruity Kick", studio_plugin::builtin::KICK_ID),
    ("Kick", studio_plugin::builtin::KICK_ID),
    ("BooBass", studio_plugin::builtin::STEPBASS_ID),
    ("Fruity 808", studio_plugin::builtin::STEPBASS_ID),
    ("TS404", studio_plugin::builtin::STEPBASS_ID),
    ("Fruity Slicer", studio_plugin::builtin::SLICER_ID),
    ("Slicex", studio_plugin::builtin::SLICER_ID),
    ("FPC", studio_plugin::builtin::PADS_ID),
    ("Fruity DrumSynth Live", studio_plugin::builtin::DRUMS_ID),
    ("Fruity Granulizer", studio_plugin::builtin::GRAIN_ID),
    ("SimSynth", studio_plugin::builtin::SYNTH_ID),
    ("SimSynth Live", studio_plugin::builtin::SYNTH_ID),
    ("WASP", studio_plugin::builtin::SYNTH_ID),
    ("WASP XT", studio_plugin::builtin::SYNTH_ID),
    ("PoiZone", studio_plugin::builtin::SYNTH_ID),
    ("Harmless", studio_plugin::builtin::SYNTH_ID),
];

/// FL effects and the built-in effect that stands in for each.
pub(crate) const EFFECT_MAP: &[(&str, &str)] = &[
    ("Fruity Reverb", studio_plugin::builtin::REVERB_ID),
    ("Fruity Reverb 2", studio_plugin::builtin::REVERB_ID),
    ("Fruity Reeverb", studio_plugin::builtin::REVERB_ID),
    ("Fruity Reeverb 2", studio_plugin::builtin::REVERB_ID),
    ("Fruity Convolver", studio_plugin::builtin::CONVOLVER_ID),
    ("Fruity Delay", studio_plugin::builtin::DELAY_ID),
    ("Fruity Delay 2", studio_plugin::builtin::DELAY_ID),
    ("Fruity Delay 3", studio_plugin::builtin::DELAY_ID),
    ("Fruity Delay Bank", studio_plugin::builtin::DELAY_ID),
    ("Fruity Parametric EQ", studio_plugin::builtin::EQ_ID),
    ("Fruity Parametric EQ 2", studio_plugin::builtin::EQ_ID),
    ("Fruity 7 Band EQualizer", studio_plugin::builtin::EQ_ID),
    ("Fruity Limiter", studio_plugin::builtin::LIMITER_ID),
    ("Fruity Compressor", studio_plugin::builtin::COMPRESSOR_ID),
    (
        "Fruity Multiband Compressor",
        studio_plugin::builtin::MULTIBAND_ID,
    ),
    ("Maximus", studio_plugin::builtin::MULTIBAND_ID),
    ("Soundgoodizer", studio_plugin::builtin::MAXIMIZER_ID),
    ("Fruity Chorus", studio_plugin::builtin::CHORUS_ID),
    ("Fruity Flanger", studio_plugin::builtin::FLANGER_ID),
    ("Fruity Flangus", studio_plugin::builtin::FLANGER_ID),
    ("Fruity Phaser", studio_plugin::builtin::PHASER_ID),
    ("Fruity Filter", studio_plugin::builtin::FILTER_ID),
    ("Fruity Love Philter", studio_plugin::builtin::FILTER_ID),
    ("Fruity Fast Dist", studio_plugin::builtin::DISTORTION_ID),
    (
        "Fruity Blood Overdrive",
        studio_plugin::builtin::DISTORTION_ID,
    ),
    ("Fruity Squeeze", studio_plugin::builtin::CRUSHER_ID),
    ("Fruity WaveShaper", studio_plugin::builtin::WAVESHAPER_ID),
    (
        "Fruity Soft Clipper",
        studio_plugin::builtin::SOFT_CLIPPER_ID,
    ),
    ("Fruity Stereo Enhancer", studio_plugin::builtin::STEREO_ID),
    ("Fruity Stereo Shaper", studio_plugin::builtin::STEREO_ID),
    ("Fruity Vocoder", studio_plugin::builtin::VOCODER_ID),
    ("Vocodex", studio_plugin::builtin::VOCODER_ID),
    ("Pitcher", studio_plugin::builtin::PITCH_CORRECTOR_ID),
    ("Fruity Spectroman", studio_plugin::builtin::SPECTRUM_ID),
];
