//! Stack constants: sizes, ranges and the tables behind choice parameters.

/// Registry id.
pub const STACK_ID: &str = "openstudio.stack";
/// Menu name.
pub(super) const NAME: &str = "Stack";

/// Oscillators per voice.
pub(super) const OSCILLATORS: usize = 4;
/// Most detuned saws in one hyper-saw oscillator.
pub(super) const MAX_HYPER: usize = 9;
/// Filters per voice.
pub(super) const FILTERS: usize = 2;
/// Envelopes per voice. Envelope 1 shapes the amplitude, envelope 2 the filters.
pub(super) const ENVELOPES: usize = 4;
/// Global low-frequency oscillators.
pub(super) const LFOS: usize = 2;
/// Modulation matrix slots.
pub(super) const MOD_SLOTS: usize = 8;
/// Most voices one note stacks in unison.
pub(super) const MAX_UNISON: usize = 8;
/// Voice slots, shared by all notes and their unison copies.
pub(super) const POLYPHONY: usize = 16;

/// Frames between updates of modulation, pitch and filter coefficients.
pub(super) const CONTROL_FRAMES: usize = 16;
/// Tempo used when the host reports none, such as a stopped transport in tests.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
/// Seconds per minute, for beats per second.
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Level under which the DC blocker's tail snaps to silence once its input
/// is that quiet too: -120 dBFS, so a stopped note ends in exact zeros.
pub(super) const DC_TAIL_FLOOR: f32 = 1.0e-6;
/// Bound on the output after the DC blocker. The saturation keeps the
/// signal under 1, but taking its DC out can lift a peak past it.
pub(super) const OUTPUT_LIMIT: f32 = 0.999;
/// Middle C, the key where key tracking is neutral.
pub(super) const KEY_CENTER: f64 = 60.0;
/// Keys over which the key modulation source spans -1 to 1.
pub(super) const KEY_SPAN: f64 = 60.0;
/// Highest MIDI key.
pub(super) const MAX_KEY: u8 = 127;
/// Semitones in an octave.
pub(super) const OCTAVE: f64 = 12.0;
/// Cents in a semitone.
pub(super) const CENTS: f64 = 100.0;

/// Hyper-saw detune at full amount, in semitones either side.
pub(super) const HYPER_DETUNE_SEMITONES: f64 = 1.0;
/// Hyper-saw detune at full amount on the wide curve, in semitones either side.
pub(super) const HYPER_WIDE_SEMITONES: f64 = 2.0;
/// Exponent of the wide curve's saw spacing. Inner saws sit close to the
/// centre and outer ones far out, like the classic hardware supersaw.
pub(super) const HYPER_WIDE_SPACING: f64 = 1.6;
/// Share of the centre saw that full density removes.
pub(super) const HYPER_CENTRE_DUCK: f64 = 0.5;
/// Pitch rise of a synced oscillator at full amount, in semitones.
pub(super) const SYNC_RANGE_SEMITONES: f64 = 36.0;
/// Phase modulation depth at full FM amount, in cycles.
pub(super) const FM_DEPTH: f64 = 1.5;

/// Input gain at full filter drive.
pub(super) const DRIVE_GAIN: f64 = 8.0;
/// Ladder feedback at full resonance; 4 is the edge of self-oscillation.
pub(super) const LADDER_MAX_FEEDBACK: f64 = 3.9;
/// State-variable damping at zero and full resonance.
pub(super) const SVF_DAMPING: (f64, f64) = (1.9, 0.08);
/// Lowest cutoff in hertz, and highest as a share of the sample rate.
pub(super) const MIN_CUTOFF: f64 = 20.0;
pub(super) const MAX_CUTOFF_RATIO: f64 = 0.45;
/// Formant bands are narrower than the plain band-pass at the same resonance.
pub(super) const FORMANT_DAMPING: f64 = 0.35;
/// Input lift of the ladder so heavy resonance keeps its level.
pub(super) const LADDER_MAKEUP: f64 = 0.5;
/// Modes of the shared state-variable filter.
pub(super) const SVF_LOW: usize = 0;
pub(super) const SVF_HIGH: usize = 1;
pub(super) const SVF_BAND: usize = 2;
/// Cutoff span mapped onto the five vowels of the formant filter.
pub(super) const FORMANT_SPAN: (f64, f64) = (60.0, 12_000.0);
/// Formant frequencies in hertz for A, E, I, O and U.
pub(super) const VOWELS: [[f64; 3]; 5] = [
    [730.0, 1_090.0, 2_440.0],
    [530.0, 1_840.0, 2_480.0],
    [270.0, 2_290.0, 3_010.0],
    [570.0, 840.0, 2_410.0],
    [300.0, 870.0, 2_240.0],
];
/// Level of each formant band.
pub(super) const FORMANT_GAINS: [f64; 3] = [1.0, 0.6, 0.35];

/// Modulation depth at full amount, per destination unit.
pub(super) const MOD_PITCH_SEMITONES: f64 = 24.0;
pub(super) const MOD_CUTOFF_SEMITONES: f64 = 72.0;

/// Arpeggiator: most held notes it tracks, and most notes in one chord step.
pub(super) const ARP_MAX_HELD: usize = 16;
/// Share of a step that full swing delays every second step by.
pub(super) const ARP_SWING_MAX: f64 = 0.5;
/// Seed of the random pattern, so renders repeat.
pub(super) const ARP_RANDOM_SEED: u32 = 0x2545_f491;
/// Slack, in beats, so a step that starts exactly on a block edge fires on it.
pub(super) const ARP_EPSILON: f64 = 1.0e-9;

// Choice labels. Positions are saved in projects: append only.
pub(super) const WAVES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Noise", "Hyper Saw"];
/// The hyper-saw position in `WAVES`; the others match the shared oscillator.
pub(super) const WAVE_HYPER: usize = 5;
/// The saw position in `WAVES`.
pub(super) const WAVE_SAW: usize = 2;
pub(super) const HYPER_CURVES: &[&str] = &["Classic", "Wide"];
/// The wide position in `HYPER_CURVES`.
pub(super) const HYPER_CURVE_WIDE: usize = 1;
pub(super) const PAIR_MODES: &[&str] = &["Off", "Ring", "Sync", "FM"];
pub(super) const FILTER_TYPES: &[&str] = &[
    "Off",
    "Low Pass 24",
    "Low Pass 12",
    "High Pass",
    "Band Pass",
    "Formant",
];
pub(super) const ROUTINGS: &[&str] = &["Serial", "Parallel"];
pub(super) const LFO_WAVES: &[&str] =
    &["Sine", "Triangle", "Saw Up", "Saw Down", "Square", "Random"];
pub(super) const LFO_SYNC: &[&str] = &[
    "Off", "4 Bars", "2 Bars", "1 Bar", "1/2", "1/4", "1/8", "1/16", "1/4T", "1/8T", "1/16T",
    "1/8D",
];
/// Cycle length in beats for each `LFO_SYNC` choice; zero is free rate.
pub(super) const LFO_SYNC_BEATS: [f64; 12] = [
    0.0,
    16.0,
    8.0,
    4.0,
    2.0,
    1.0,
    0.5,
    0.25,
    2.0 / 3.0,
    1.0 / 3.0,
    1.0 / 6.0,
    0.75,
];
pub(super) const MOD_SOURCES: &[&str] = &[
    "Off", "Env 1", "Env 2", "Env 3", "Env 4", "LFO 1", "LFO 2", "Velocity", "Key", "Random",
];
pub(super) const MOD_DESTINATIONS: &[&str] = &[
    "Off",
    "Pitch",
    "Osc 1 Pitch",
    "Osc 2 Pitch",
    "Osc 3 Pitch",
    "Osc 4 Pitch",
    "Osc 1 Level",
    "Osc 2 Level",
    "Osc 3 Level",
    "Osc 4 Level",
    "Hyper Detune",
    "Osc 1>2 Amount",
    "Osc 3>4 Amount",
    "Filter 1 Cutoff",
    "Filter 1 Resonance",
    "Filter 2 Cutoff",
    "Filter 2 Resonance",
    "Pan",
    "Amp",
];
pub(super) const ARP_MODES: &[&str] = &["Up", "Down", "Up Down", "Random", "Chord"];
pub(super) const ARP_RATES: &[&str] = &["1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32"];
/// Step length in beats for each `ARP_RATES` choice.
pub(super) const ARP_RATE_BEATS: [f64; 6] = [1.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125];
pub(super) const VOICE_MODES: &[&str] = &["Poly", "Mono", "Legato"];
/// The delay effect's sync choices, mirrored so Stack can show them.
pub(super) const DELAY_SYNC: &[&str] = &[
    "Off", "1/16", "1/8T", "1/8", "1/8D", "1/4T", "1/4", "1/4D", "1/2", "1/1",
];

/// Modulation source positions in `MOD_SOURCES`.
pub(super) const SOURCE_ENV: usize = 1;
pub(super) const SOURCE_LFO: usize = 5;
pub(super) const SOURCE_VELOCITY: usize = 7;
pub(super) const SOURCE_KEY: usize = 8;
pub(super) const SOURCE_RANDOM: usize = 9;
pub(super) const SOURCE_COUNT: usize = 10;
/// Modulation destination positions in `MOD_DESTINATIONS`.
pub(super) const DEST_PITCH: usize = 1;
pub(super) const DEST_OSC_PITCH: usize = 2;
pub(super) const DEST_OSC_LEVEL: usize = 6;
pub(super) const DEST_DETUNE: usize = 10;
pub(super) const DEST_PAIR_AMOUNT: usize = 11;
pub(super) const DEST_CUTOFF: [usize; FILTERS] = [13, 15];
pub(super) const DEST_RESONANCE: [usize; FILTERS] = [14, 16];
pub(super) const DEST_PAN: usize = 17;
pub(super) const DEST_AMP: usize = 18;
pub(super) const DEST_COUNT: usize = 19;
/// Highest frequency an oscillator reaches, as a share of the sample rate.
pub(super) const MAX_STEP: f64 = 0.45;
/// Hash multiplier of the random LFO.
pub(super) const RANDOM_LFO_HASH: u64 = 0x9e37_79b9_7f4a_7c15;
/// Hash multiplier that gives each started note its own oscillator phases.
pub(super) const NOTE_SEED_HASH: u32 = 0x9e37_79b9;

/// Pitch wander of each voice at full drift, in cents either side.
pub(super) const DRIFT_CENTS: f64 = 6.0;
/// Seconds between new drift targets, and the time the pitch takes to slide
/// most of the way there.
pub(super) const DRIFT_PERIOD_SECONDS: f64 = 0.35;
/// Salt that gives drift and random phase their own random stream, so the
/// voice's noise stream stays as it was.
pub(super) const DRIFT_SEED_SALT: u32 = 0x85eb_ca6b;
