//! Sound roles, genres and the tags that place a factory preset in a song.

use serde::{Deserialize, Serialize};

/// The part a sound plays in an arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundRole {
    /// Bass drum.
    Kick,
    /// Snare drum or rim.
    Snare,
    /// Hand clap.
    Clap,
    /// Closed or open hi-hat.
    Hat,
    /// Toms, shakers and other percussion.
    Perc,
    /// Sine-like bass under 100 Hz, including long 808 tails.
    SubBass,
    /// Bass with harmonics: reese, growl, pluck and acid lines.
    Bass,
    /// Sustained chords.
    Pad,
    /// Pianos, electric pianos and organs.
    Keys,
    /// Short tonal hits for chords or melodies.
    Pluck,
    /// Main melody voice.
    Lead,
    /// Fast repeating patterns.
    Arp,
    /// Bells and mallets.
    Bell,
    /// Brass and chord stabs.
    Stab,
    /// Risers, sweeps, drones and hits.
    Fx,
}

impl SoundRole {
    /// Every role, in table order.
    pub const ALL: [Self; 15] = [
        Self::Kick,
        Self::Snare,
        Self::Clap,
        Self::Hat,
        Self::Perc,
        Self::SubBass,
        Self::Bass,
        Self::Pad,
        Self::Keys,
        Self::Pluck,
        Self::Lead,
        Self::Arp,
        Self::Bell,
        Self::Stab,
        Self::Fx,
    ];

    /// The snake_case name used on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::Clap => "clap",
            Self::Hat => "hat",
            Self::Perc => "perc",
            Self::SubBass => "sub_bass",
            Self::Bass => "bass",
            Self::Pad => "pad",
            Self::Keys => "keys",
            Self::Pluck => "pluck",
            Self::Lead => "lead",
            Self::Arp => "arp",
            Self::Bell => "bell",
            Self::Stab => "stab",
            Self::Fx => "fx",
        }
    }

    /// Parses a snake_case name, ignoring case.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|role| role.as_str().eq_ignore_ascii_case(name.trim()))
    }
}

/// A genre a sound suits. Names match the song planner's genres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    /// Lo-fi hip hop.
    Lofi,
    /// Trap.
    Trap,
    /// House.
    House,
    /// Techno.
    Techno,
    /// Drill.
    Drill,
    /// Pop.
    Pop,
    /// Film and trailer music.
    Cinematic,
    /// Ambient.
    Ambient,
    /// R&B.
    Rnb,
    /// Drum and bass.
    Dnb,
    /// New jerk.
    Jerk,
    /// Plugg.
    Plugg,
    /// Plugg with R&B chords.
    Pluggnb,
    /// Rage.
    Rage,
    /// Jersey club.
    JerseyClub,
    /// UK jerk.
    UkJerk,
}

impl Genre {
    /// Every genre.
    pub const ALL: [Self; 16] = [
        Self::Lofi,
        Self::Trap,
        Self::House,
        Self::Techno,
        Self::Drill,
        Self::Pop,
        Self::Cinematic,
        Self::Ambient,
        Self::Rnb,
        Self::Dnb,
        Self::Jerk,
        Self::Plugg,
        Self::Pluggnb,
        Self::Rage,
        Self::JerseyClub,
        Self::UkJerk,
    ];

    /// The snake_case name used on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lofi => "lofi",
            Self::Trap => "trap",
            Self::House => "house",
            Self::Techno => "techno",
            Self::Drill => "drill",
            Self::Pop => "pop",
            Self::Cinematic => "cinematic",
            Self::Ambient => "ambient",
            Self::Rnb => "rnb",
            Self::Dnb => "dnb",
            Self::Jerk => "jerk",
            Self::Plugg => "plugg",
            Self::Pluggnb => "pluggnb",
            Self::Rage => "rage",
            Self::JerseyClub => "jersey_club",
            Self::UkJerk => "uk_jerk",
        }
    }

    /// Parses a snake_case name, ignoring case.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|genre| genre.as_str().eq_ignore_ascii_case(name.trim()))
    }
}

/// Where one factory instrument preset fits in a song.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundTags {
    /// Stable preset id, from `FactoryPreset::id`.
    pub id: &'static str,
    /// The part it plays.
    pub role: SoundRole,
    /// Genres it suits, best first.
    pub genres: &'static [Genre],
    /// 0 is dark and muffled, 1 is bright and cutting.
    pub brightness: f32,
    /// MIDI key that plays the role on a kit instrument (38 snare on Drum
    /// Synth); `None` means any key plays it pitched.
    pub key: Option<u8>,
}

/// One insert effect of a role's chain: a processor and the parameters that
/// differ from its defaults, by name in plain units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxStep {
    /// Effect processor id.
    pub processor: &'static str,
    /// Parameter name and plain value.
    pub values: &'static [(&'static str, f64)],
}

/// The insert chain recommended for a role, first effect first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxRecipe {
    /// The role it suits.
    pub role: SoundRole,
    /// Effects in chain order.
    pub steps: &'static [FxStep],
}
