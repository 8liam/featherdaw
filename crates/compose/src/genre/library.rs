//! Looking up genre data.

use studio_core::time::Bpm;

use crate::theory::Key;

use super::config::*;
use super::types::{Genre, GenreProfile, MixTarget, ProgressionEntry, VibeMatch};

impl Genre {
    /// Every supported genre.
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

    fn data(self) -> &'static GenreData {
        match self {
            Self::Lofi => &LOFI,
            Self::Trap => &TRAP,
            Self::House => &HOUSE,
            Self::Techno => &TECHNO,
            Self::Drill => &DRILL,
            Self::Pop => &POP,
            Self::Cinematic => &CINEMATIC,
            Self::Ambient => &AMBIENT,
            Self::Rnb => &RNB,
            Self::Dnb => &DNB,
            Self::Jerk => &JERK,
            Self::Plugg => &PLUGG,
            Self::Pluggnb => &PLUGGNB,
            Self::Rage => &RAGE,
            Self::JerseyClub => &JERSEY_CLUB,
            Self::UkJerk => &UK_JERK,
        }
    }
}

/// Tempo range, keys and progressions of a genre.
pub fn genre_profile(genre: Genre) -> GenreProfile {
    let data = genre.data();
    let [bpm_min, bpm_default, bpm_max] = data.bpm;
    GenreProfile {
        genre,
        bpm_min: Bpm(bpm_min),
        bpm_max: Bpm(bpm_max),
        bpm_default: Bpm(bpm_default),
        keys: data
            .keys
            .iter()
            .filter_map(|(root, scale)| Some(Key::new(root.parse().ok()?, *scale)))
            .collect(),
        progressions: data
            .progressions
            .iter()
            .map(|(numerals, scale, vibes)| ProgressionEntry {
                numerals: (*numerals).to_owned(),
                scale: *scale,
                vibes: vibes.iter().map(|vibe| (*vibe).to_owned()).collect(),
            })
            .collect(),
        mix: genre.mix_target(),
        notes: data.notes.iter().map(|note| (*note).to_owned()).collect(),
    }
}

impl Genre {
    /// Loudness of full sections and how the mix places the core parts.
    pub fn mix_target(self) -> MixTarget {
        let (loudness_lufs, center_core) = self.data().mix;
        MixTarget {
            loudness_lufs,
            center_core,
        }
    }
}

/// Progressions of any genre tagged with `vibe`, ignoring case.
pub fn progressions_by_vibe(vibe: &str) -> Vec<VibeMatch> {
    let vibe = vibe.trim();
    Genre::ALL
        .into_iter()
        .flat_map(|genre| {
            genre_profile(genre)
                .progressions
                .into_iter()
                .filter(|entry| entry.vibes.iter().any(|v| v.eq_ignore_ascii_case(vibe)))
                .map(move |progression| VibeMatch { genre, progression })
        })
        .collect()
}
