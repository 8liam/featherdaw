//! Preset file constants.

/// Version written by this build. Files with a higher version are refused.
pub const PRESET_VERSION: u32 = 1;

/// Most tags one preset keeps.
pub const MAX_TAGS: usize = 12;
/// Most characters of one tag.
pub const MAX_TAG_CHARS: usize = 24;

/// Words that mark a level parameter, matched against whole words of the
/// parameter name, ignoring case. Randomize leaves these alone so it never
/// makes a sound much louder.
pub const LEVEL_WORDS: &[&str] = &[
    "gain", "output", "out", "volume", "vol", "level", "master", "makeup", "trim", "ceiling",
];
/// Words that mark a parameter that can run away near its top, such as
/// delay feedback. Wild randomize keeps these below `RISKY_CEILING`.
pub const RISKY_WORDS: &[&str] = &["feedback", "resonance", "res", "q", "regen"];
/// Highest knob position, 0 to 1, wild randomize gives a risky parameter.
pub const RISKY_CEILING: f64 = 0.8;
/// Most a subtle randomize moves a continuous knob, as a share of its travel.
pub const SUBTLE_SPAN: f64 = 0.1;
/// Chance, 0 to 1, that a subtle randomize moves a stepped parameter one step.
pub const SUBTLE_STEP_CHANCE: f64 = 0.25;
