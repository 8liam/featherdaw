//! Formant Shifter constants.

/// Registry id.
pub const FORMANT_ID: &str = "openstudio.formant";
/// Menu name.
pub(super) const NAME: &str = "Formant Shifter";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const FORMANT: u32 = 0;
pub(super) const PITCH: u32 = 1;
pub(super) const CHARACTER: u32 = 2;
pub(super) const THROAT: u32 = 3;
pub(super) const MIX: u32 = 4;
pub(super) const MODE: u32 = 5;

/// Parameter names.
pub(super) const FORMANT_NAME: &str = "Formant";
pub(super) const PITCH_NAME: &str = "Pitch";
pub(super) const CHARACTER_NAME: &str = "Character";
pub(super) const THROAT_NAME: &str = "Throat";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const MODE_NAME: &str = "Mode";

/// Ranges and defaults. Formant and pitch are in semitones; Character and
/// Throat run from -1 to 1.
pub(super) const FORMANT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const FORMANT_DEFAULT: f64 = 0.0;
pub(super) const PITCH_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const PITCH_DEFAULT: f64 = 0.0;
pub(super) const CHARACTER_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const CHARACTER_DEFAULT: f64 = 0.0;
pub(super) const THROAT_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const THROAT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// Mode choices, by index.
pub(super) const MODE_LABELS: [&str; 2] = ["Quality", "Low latency"];
pub(super) const QUALITY: usize = 0;
pub(super) const LOW_LATENCY: usize = 1;
pub(super) const MODE_COUNT: usize = MODE_LABELS.len();

/// Semitones Character adds to the formants and to the pitch at full
/// scale: up for a smaller, brighter voice, down for a bigger, darker one.
/// The sums stay inside the Formant and Pitch ranges.
pub(super) const CHARACTER_FORMANT_SEMITONES: f64 = 4.0;
pub(super) const CHARACTER_PITCH_SEMITONES: f64 = 5.0;
/// Warp tilt at full Throat, below the warp's 1 kHz pivot. Full Throat
/// pulls a 500 Hz first formant down by about 4 semitones.
pub(super) const THROAT_TILT: f64 = 0.35;

/// Pitch shifter windows of each mode in ms; half of one is its latency.
pub(super) const WINDOW_MS: [f64; MODE_COUNT] = [40.0, 8.0];
/// Formant transform frames of each mode in seconds, before rounding up to
/// a power of two. The short frame resolves the envelope less finely.
pub(super) const FRAME_SECONDS: [f64; MODE_COUNT] = [0.04, 0.01];
/// Pitch ratios this close to one skip the shifter's taps.
pub(super) const PITCH_UNITY: f64 = 1.0e-6;

pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;

/// Editor picture: the note whose harmonics it draws and how many, the
/// vowel's formants (Hz, height, width in octaves), the envelope floor,
/// and the height of the input's faint envelope.
pub(super) const PICTURE_ROOT_HZ: f64 = 140.0;
pub(super) const PICTURE_HARMONICS: usize = 40;
pub(super) const PICTURE_FORMANTS: [(f64, f64, f64); 3] = [
    (650.0, 0.9, 0.35),
    (1_250.0, 0.65, 0.3),
    (2_700.0, 0.4, 0.25),
];
pub(super) const PICTURE_FLOOR: f64 = 0.04;
pub(super) const PICTURE_SOURCE_HEIGHT: f64 = 0.35;
/// Points the envelope is drawn with across the frequency axis.
pub(super) const PICTURE_POINTS: usize = 96;
