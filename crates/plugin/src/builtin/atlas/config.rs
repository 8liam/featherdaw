//! Atlas constants: ids, limits, parameter layout and built-in patch names.

/// Processor id. Saved in projects.
pub const ATLAS_ID: &str = "openstudio.atlas";
/// Menu name.
pub(super) const NAME: &str = "Atlas";

/// Number of layers, each with its own patch.
pub const ATLAS_LAYERS: usize = 4;
/// File extensions Atlas loads as patches, lower case.
pub const ATLAS_PATCH_EXTENSIONS: [&str; 2] = [SFZ_EXTENSION, SF2_EXTENSION];
pub(super) const SFZ_EXTENSION: &str = "sfz";
pub(super) const SF2_EXTENSION: &str = "sf2";

/// Voices shared by all layers. Each layer and stacked region takes one.
pub(super) const MAX_VOICES: usize = 64;
/// Keys held in mono mode, for falling back to the previous key.
pub(super) const HELD_KEYS: usize = 16;
/// MIDI keys.
pub(super) const KEYS: usize = 128;
pub(super) const MAX_KEY: u8 = 127;
/// MIDI velocity range used by SFZ and SF2 zones.
pub(super) const MAX_VELOCITY: f32 = 127.0;

/// Parameter ids. Saved in projects: never renumber.
pub(super) const LEVEL: usize = 0;
pub(super) const VOICE_MODE: usize = 1;
pub(super) const GLIDE: usize = 2;
pub(super) const POLYPHONY: usize = 3;
pub(super) const BEND_RANGE: usize = 4;
pub(super) const CHORUS_MIX: usize = 5;
pub(super) const CHORUS_RATE: usize = 6;
pub(super) const CHORUS_DEPTH: usize = 7;
pub(super) const DELAY_MIX: usize = 8;
pub(super) const DELAY_TIME: usize = 9;
pub(super) const DELAY_FEEDBACK: usize = 10;
pub(super) const REVERB_MIX: usize = 11;
pub(super) const REVERB_SIZE: usize = 12;
pub(super) const REVERB_DECAY: usize = 13;
/// First layer parameter; layer `n` starts at `LAYER_BASE + n * LAYER_STRIDE`.
pub(super) const LAYER_BASE: usize = 14;
pub(super) const LAYER_STRIDE: usize = 14;
/// Offsets inside one layer's block.
pub(super) const L_VOLUME: usize = 0;
pub(super) const L_PAN: usize = 1;
pub(super) const L_TRANSPOSE: usize = 2;
pub(super) const L_TUNE: usize = 3;
pub(super) const L_KEY_LOW: usize = 4;
pub(super) const L_KEY_HIGH: usize = 5;
pub(super) const L_ENVELOPE: usize = 6;
pub(super) const L_ATTACK: usize = 7;
pub(super) const L_DECAY: usize = 8;
pub(super) const L_SUSTAIN: usize = 9;
pub(super) const L_RELEASE: usize = 10;
pub(super) const L_FILTER: usize = 11;
pub(super) const L_CUTOFF: usize = 12;
pub(super) const L_RESONANCE: usize = 13;
pub(super) const PARAM_COUNT: usize = LAYER_BASE + ATLAS_LAYERS * LAYER_STRIDE;

/// Voice mode choices.
pub(super) const VOICE_MODES: &[&str] = &["Poly", "Mono", "Legato"];
pub(super) const MODE_MONO: usize = 1;
pub(super) const MODE_LEGATO: usize = 2;
/// Envelope source choices: the region's own envelope or the layer ADSR.
pub(super) const ENVELOPES: &[&str] = &["Patch", "Layer"];
pub(super) const ENVELOPE_LAYER: usize = 1;
/// Filter choices, matching `FilterState::next` modes after "Off".
pub(super) const FILTERS: &[&str] = &["Off", "Low Pass", "High Pass", "Band Pass"];

/// Resonance 0..1 maps to SVF damping `DAMPING_MAX - r * DAMPING_RANGE`.
pub(super) const DAMPING_MAX: f64 = 2.0;
pub(super) const DAMPING_RANGE: f64 = 1.83;
/// Cents per semitone.
pub(super) const CENTS: f64 = 100.0;
/// Fastest envelope stage, in seconds, so a zero time cannot click.
pub(super) const MIN_STAGE_SECONDS: f64 = 0.001;
/// Level under which a releasing voice is freed.
pub(super) const SILENT_LEVEL: f64 = 1.0e-5;
/// Release curve: the level falls by this factor over the release time.
pub(super) const RELEASE_FLOOR: f64 = 0.001;

/// Built-in patches, generated at first use. Original sounds made from
/// simple waveforms; nothing is bundled or fetched.
/// Append new names only: projects save patches by name.
pub const ATLAS_BUILTIN_PATCHES: [&str; 10] = [
    GLASS_KEYS,
    SOFT_PAD,
    ROUND_BASS,
    NYLON_PLUCK,
    DRAWBAR_ORGAN,
    MUSIC_BOX,
    TINE_EP,
    TUBULAR_BELL,
    AIR_CHOIR,
    BREATH_FLUTE,
];
pub(super) const GLASS_KEYS: &str = "Glass Keys";
pub(super) const SOFT_PAD: &str = "Soft Pad";
pub(super) const ROUND_BASS: &str = "Round Bass";
pub(super) const NYLON_PLUCK: &str = "Nylon Pluck";
pub(super) const DRAWBAR_ORGAN: &str = "Drawbar Organ";
pub(super) const MUSIC_BOX: &str = "Music Box";
pub(super) const TINE_EP: &str = "Tine EP";
pub(super) const TUBULAR_BELL: &str = "Tubular Bell";
pub(super) const AIR_CHOIR: &str = "Air Choir";
pub(super) const BREATH_FLUTE: &str = "Breath Flute";
/// Patch on layer 1 of a new Atlas.
pub(super) const DEFAULT_PATCH: &str = GLASS_KEYS;
/// Rate of the generated built-in samples.
pub(super) const BUILTIN_RATE: f64 = 48_000.0;
/// Root keys of the one-shot built-ins, one region per root.
pub(super) const ONE_SHOT_ROOTS: [u8; 4] = [36, 48, 60, 72];
/// Root keys of the looped built-ins: one band-limited cycle per octave.
pub(super) const CYCLE_ROOTS: [u8; 8] = [24, 36, 48, 60, 72, 84, 96, 108];
/// Length of one looped cycle in frames.
pub(super) const CYCLE_FRAMES: usize = 2_048;
/// Length of a one-shot built-in sample in seconds.
pub(super) const ONE_SHOT_SECONDS: f64 = 1.2;
/// Formants of the choir's open "ah" vowel: centre and width in hertz, and
/// weight.
pub(super) const CHOIR_FORMANTS: [(f64, f64, f64); 3] = [
    (700.0, 140.0, 1.0),
    (1_150.0, 180.0, 0.6),
    (2_700.0, 300.0, 0.25),
];
/// Choir harmonics outside every formant keep this much of their level.
pub(super) const CHOIR_FLOOR: f64 = 0.06;
/// Partials of the struck bells: frequency ratio, level and decay rate per
/// second. Inharmonic ratios give the metallic strike.
pub(super) const TUBULAR_PARTIALS: [(f64, f64, f64); 5] = [
    (1.0, 1.0, 0.9),
    (2.76, 0.55, 1.6),
    (5.40, 0.35, 2.6),
    (8.93, 0.2, 4.0),
    (13.34, 0.1, 6.0),
];
pub(super) const MUSIC_BOX_PARTIALS: [(f64, f64, f64); 4] = [
    (1.0, 1.0, 2.6),
    (2.0, 0.12, 4.0),
    (5.4, 0.3, 9.0),
    (9.1, 0.12, 16.0),
];
