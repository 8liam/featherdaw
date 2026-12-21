//! Pitch shifter constants.

/// Registry id.
pub const PITCH_SHIFTER_ID: &str = "openstudio.pitch_shifter";
/// Menu name.
pub(super) const NAME: &str = "Pitch Shifter";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const PITCH: u32 = 0;
pub(super) const FINE: u32 = 1;
pub(super) const WINDOW: u32 = 2;
pub(super) const MIX: u32 = 3;
pub(super) const FORMANT: u32 = 4;
pub(super) const KEEP_FORMANTS: u32 = 5;

/// Parameter names.
pub(super) const PITCH_NAME: &str = "Pitch";
pub(super) const FINE_NAME: &str = "Fine";
pub(super) const WINDOW_NAME: &str = "Window";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const FORMANT_NAME: &str = "Formant";
pub(super) const KEEP_FORMANTS_NAME: &str = "Keep formants";

/// Ranges and defaults. Pitch is in semitones, fine in cents.
pub(super) const PITCH_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const PITCH_DEFAULT: f64 = 0.0;
pub(super) const FINE_RANGE: (f64, f64) = (-100.0, 100.0);
pub(super) const FINE_DEFAULT: f64 = 0.0;
pub(super) const WINDOW_RANGE: (f64, f64) = (10.0, 120.0);
pub(super) const WINDOW_DEFAULT: f64 = 50.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
/// Formant shift in semitones from the input's own formants. Applies while
/// formants are kept.
pub(super) const FORMANT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const FORMANT_DEFAULT: f64 = 0.0;
/// Off by default, so formants follow the pitch as they always did.
pub(super) const KEEP_FORMANTS_DEFAULT: bool = false;

pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;
pub(super) const CENTS_PER_SEMITONE: f64 = 100.0;

/// Editor picture: the note whose harmonics it draws, how many, where its
/// formant peaks and how wide it is in octaves, and the heights of the
/// source (faint) and shifted harmonics.
pub(super) const PICTURE_ROOT_HZ: f64 = 110.0;
pub(super) const PICTURE_HARMONICS: usize = 24;
pub(super) const PICTURE_FORMANT_HZ: f64 = 700.0;
pub(super) const PICTURE_FORMANT_OCTAVES: f64 = 1.6;
pub(super) const PICTURE_SOURCE_HEIGHT: f64 = 0.35;
pub(super) const PICTURE_SHIFTED_HEIGHT: f64 = 0.95;
