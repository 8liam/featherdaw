//! Vocoder constants.

/// Registry id.
pub const VOCODER_ID: &str = "openstudio.vocoder";
/// Menu name.
pub(super) const NAME: &str = "Vocoder";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const BANDS: u32 = 0;
pub(super) const CARRIER: u32 = 1;
pub(super) const PITCH: u32 = 2;
pub(super) const CHORD: u32 = 3;
pub(super) const LOW: u32 = 4;
pub(super) const HIGH: u32 = 5;
pub(super) const SHIFT: u32 = 6;
pub(super) const WIDTH: u32 = 7;
pub(super) const ATTACK: u32 = 8;
pub(super) const RELEASE: u32 = 9;
pub(super) const OUTPUT: u32 = 10;
pub(super) const MIX: u32 = 11;
pub(super) const SOURCE: u32 = 12;
pub(super) const SIBILANCE: u32 = 13;
pub(super) const GLIDE: u32 = 14;
pub(super) const NOTE_RELEASE: u32 = 15;
pub(super) const DETUNE: u32 = 16;

/// Parameter names.
pub(super) const BANDS_NAME: &str = "Bands";
pub(super) const CARRIER_NAME: &str = "Carrier";
pub(super) const PITCH_NAME: &str = "Pitch (MIDI)";
pub(super) const CHORD_NAME: &str = "Chord";
pub(super) const LOW_NAME: &str = "Low band";
pub(super) const HIGH_NAME: &str = "High band";
pub(super) const SHIFT_NAME: &str = "Formant shift";
pub(super) const WIDTH_NAME: &str = "Band width";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const SOURCE_NAME: &str = "Carrier source";
pub(super) const SIBILANCE_NAME: &str = "Sibilance";
pub(super) const GLIDE_NAME: &str = "Glide";
pub(super) const NOTE_RELEASE_NAME: &str = "Note release";
pub(super) const DETUNE_NAME: &str = "Detune";

/// Band counts, in value order. New counts go at the end: saved projects
/// store the index.
pub(super) const BANDS_LABELS: [&str; 4] = ["8", "16", "24", "32"];
pub(super) const BAND_COUNTS: [usize; 4] = [8, 16, 24, 32];
pub(super) const BANDS_DEFAULT: usize = 1;
pub(super) const MAX_BANDS: usize = 32;

/// Where the carrier comes from, in value order: the internal oscillators
/// at the set pitch, the sidechain key (a synth sent with "Sidechain to
/// this track"), or the internal oscillators playing the notes routed to
/// this track (a channel's note target).
pub(super) const SOURCE_LABELS: [&str; 3] = ["Internal", "Sidechain", "MIDI"];
pub(super) const SOURCE_SIDECHAIN: usize = 1;
pub(super) const SOURCE_MIDI: usize = 2;
pub(super) const SOURCE_DEFAULT: usize = 0;

/// Carrier waves, in value order.
pub(super) const CARRIER_LABELS: [&str; 5] = ["Saw", "Pulse", "Noise", "Saw and noise", "Supersaw"];
pub(super) const SAW: u32 = 0;
pub(super) const PULSE: u32 = 1;
pub(super) const NOISE: u32 = 2;
pub(super) const SAW_NOISE: u32 = 3;
pub(super) const SUPERSAW: u32 = 4;
pub(super) const CARRIER_DEFAULT: usize = SAW as usize;
/// Noise share of the `Saw and noise` carrier.
pub(super) const NOISE_BLEND: f32 = 0.3;

/// Chords as semitone offsets from the pitch, in value order.
pub(super) const CHORD_LABELS: [&str; 5] = ["Unison", "Fifth", "Minor", "Major", "Stack"];
pub(super) const CHORDS: [&[f64]; 5] = [
    &[0.0],
    &[0.0, 7.0],
    &[0.0, 3.0, 7.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 7.0, 12.0, 19.0],
];
pub(super) const MAX_VOICES: usize = 4;
pub(super) const CHORD_DEFAULT: usize = 0;

/// Ranges and defaults.
pub(super) const PITCH_RANGE: (f64, f64) = (24.0, 84.0);
pub(super) const PITCH_DEFAULT: f64 = 45.0;
pub(super) const LOW_RANGE: (f64, f64) = (50.0, 1_000.0);
pub(super) const LOW_DEFAULT: f64 = 120.0;
pub(super) const HIGH_RANGE: (f64, f64) = (2_000.0, 16_000.0);
pub(super) const HIGH_DEFAULT: f64 = 8_000.0;
pub(super) const SHIFT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const SHIFT_DEFAULT: f64 = 0.0;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.25, 2.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.5, 100.0);
pub(super) const ATTACK_DEFAULT: f64 = 4.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (5.0, 1_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 60.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const SIBILANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SIBILANCE_DEFAULT: f64 = 0.0;
pub(super) const GLIDE_RANGE: (f64, f64) = (0.0, 1_000.0);
pub(super) const GLIDE_DEFAULT: f64 = 0.0;
pub(super) const NOTE_RELEASE_RANGE: (f64, f64) = (5.0, 2_000.0);
pub(super) const NOTE_RELEASE_DEFAULT: f64 = 120.0;
pub(super) const DETUNE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DETUNE_DEFAULT: f64 = 0.4;

/// Voices the MIDI carrier plays at once. A chord setting takes one voice
/// per chord note for every held key.
pub(super) const MIDI_VOICES: usize = 8;
/// Attack of each MIDI voice, in milliseconds: short, but no click.
pub(super) const NOTE_ATTACK_MS: f64 = 3.0;
/// A released MIDI voice this quiet stops and frees itself.
pub(super) const VOICE_SILENT: f32 = 1.0e-4;
/// Pitch bend range of the MIDI carrier, in semitones each way.
pub(super) const BEND_SEMITONES: f64 = 2.0;

/// Supersaw: saws per voice, each detuned by its share of
/// `SUPERSAW_CENTS` times Detune, from a spread start phase so they do not
/// start in step.
pub(super) const SUPERSAW_SAWS: usize = 5;
pub(super) const SUPERSAW_SPREAD: [f64; SUPERSAW_SAWS] = [-1.0, -0.45, 0.0, 0.45, 1.0];
pub(super) const SUPERSAW_PHASES: [f64; SUPERSAW_SAWS] = [0.0, 0.31, 0.62, 0.17, 0.83];
pub(super) const SUPERSAW_CENTS: f64 = 40.0;
pub(super) const CENTS_PER_SEMITONE: f64 = 100.0;

/// Corner of the high-passed input mixed back in for consonants such as
/// "s" and "t", which a pitched carrier cannot spell.
pub(super) const SIBILANCE_HZ: f64 = 5_000.0;
/// Q of each of the two cascaded sibilance high-pass stages (Butterworth).
pub(super) const SIBILANCE_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Gain on the sibilance band at full amount.
pub(super) const SIBILANCE_GAIN: f32 = 2.0;

/// Highest band centre as a share of the sample rate.
pub(super) const MAX_BAND_RATIO: f64 = 0.45;
/// Gain on the summed bands at `MAKEUP_BANDS` bands. Narrower bands pass
/// less, so the gain grows with the band count by `MAKEUP_POWER`.
pub(super) const MAKEUP: f64 = 11.0;
pub(super) const MAKEUP_BANDS: f64 = 8.0;
pub(super) const MAKEUP_POWER: f64 = 0.8;
/// MIDI note of 440 Hz.
pub(super) const A4_NOTE: f64 = 69.0;
pub(super) const A4_HZ: f64 = 440.0;
pub(super) const NOISE_SEED: u32 = 0x00c0_ffee;

/// Semitones per octave, for the editor's band picture.
pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;

/// Band meter floor, in dB: a band this quiet draws empty.
pub(super) const BAND_METER_FLOOR_DB: f32 = -60.0;
/// Level shown for a silent band, below the floor.
pub(super) const BAND_METER_SILENCE: f32 = 1.0e-6;
