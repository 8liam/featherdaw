//! Tempo ranges, keys and progressions per genre.

use crate::theory::ScaleKind::{self, *};

pub(super) struct GenreData {
    /// Minimum, default and maximum.
    pub bpm: [f64; 3],
    pub keys: &'static [(&'static str, ScaleKind)],
    pub progressions: &'static [(&'static str, ScaleKind, &'static [&'static str])],
}

pub(super) const LOFI: GenreData = GenreData {
    bpm: [60.0, 80.0, 95.0],
    keys: &[("C", Major), ("F", Major), ("D", Dorian), ("A", Minor)],
    progressions: &[
        ("ii7-V7-Imaj7-vi7", Major, &["chill", "jazzy", "warm"]),
        ("Imaj7-iii7-vi7-IVmaj7", Major, &["nostalgic", "dreamy"]),
        ("i9-IV9", Dorian, &["chill", "study", "mellow"]),
    ],
};

pub(super) const TRAP: GenreData = GenreData {
    bpm: [130.0, 140.0, 170.0],
    keys: &[
        ("C#", Minor),
        ("F", Minor),
        ("G", Phrygian),
        ("A", HarmonicMinor),
    ],
    progressions: &[
        ("i-VI-III-VII", Minor, &["dark", "epic", "emotional"]),
        ("i-bII-i-bII", Phrygian, &["dark", "menacing"]),
        ("i-iv-V-i", HarmonicMinor, &["eerie", "tense"]),
    ],
};

pub(super) const HOUSE: GenreData = GenreData {
    bpm: [118.0, 124.0, 130.0],
    keys: &[("A", Minor), ("C", Minor), ("F", Dorian), ("G", Major)],
    progressions: &[
        ("i7-iv7", Dorian, &["groovy", "deep"]),
        ("i-VII-VI-VII", Minor, &["driving", "uplifting"]),
        ("ii7-V7-Imaj7", Major, &["soulful", "happy"]),
    ],
};

pub(super) const TECHNO: GenreData = GenreData {
    bpm: [125.0, 132.0, 150.0],
    keys: &[("A", Minor), ("E", Phrygian), ("F", Minor)],
    progressions: &[
        ("i", Minor, &["hypnotic", "driving"]),
        ("i-bII", Phrygian, &["dark", "tense"]),
        ("i-VI", Minor, &["dark", "emotional"]),
    ],
};

pub(super) const DRILL: GenreData = GenreData {
    bpm: [138.0, 142.0, 150.0],
    keys: &[("C#", Minor), ("D", HarmonicMinor), ("F#", Phrygian)],
    progressions: &[
        ("i-VI-iv-V", HarmonicMinor, &["dark", "menacing"]),
        ("i-VI-VII-i", Minor, &["gritty", "cold"]),
        ("i-bII-i-vii", Phrygian, &["eerie", "tense"]),
    ],
};

pub(super) const POP: GenreData = GenreData {
    bpm: [90.0, 115.0, 130.0],
    keys: &[("C", Major), ("G", Major), ("D", Major), ("A", Minor)],
    progressions: &[
        ("I-V-vi-IV", Major, &["happy", "uplifting", "anthemic"]),
        ("vi-IV-I-V", Major, &["emotional", "hopeful"]),
        ("I-vi-IV-V", Major, &["nostalgic", "sweet"]),
    ],
};

pub(super) const CINEMATIC: GenreData = GenreData {
    bpm: [60.0, 90.0, 120.0],
    keys: &[("D", Minor), ("C", Minor), ("E", Minor), ("F", Lydian)],
    progressions: &[
        ("i-VI-III-VII", Minor, &["epic", "heroic"]),
        ("i-iv-VI-V", HarmonicMinor, &["tense", "dramatic"]),
        ("I-II-I", Lydian, &["wonder", "dreamy"]),
    ],
};

pub(super) const AMBIENT: GenreData = GenreData {
    bpm: [60.0, 70.0, 90.0],
    keys: &[("C", Lydian), ("D", Dorian), ("A", Minor)],
    progressions: &[
        ("Imaj7-II", Lydian, &["airy", "dreamy"]),
        ("i9-IV", Dorian, &["calm", "spacious"]),
        ("Isus2-IVsus2", Major, &["calm", "meditative"]),
    ],
};

pub(super) const RNB: GenreData = GenreData {
    bpm: [60.0, 75.0, 100.0],
    keys: &[("F", Major), ("Bb", Major), ("G", Minor), ("Eb", Dorian)],
    progressions: &[
        ("IVmaj7-iii7-vi7", Major, &["smooth", "sensual"]),
        ("ii9-V9-Imaj9", Major, &["warm", "jazzy"]),
        ("i9-iv9-VImaj7-V7", Minor, &["moody", "late-night"]),
    ],
};

pub(super) const DNB: GenreData = GenreData {
    bpm: [165.0, 174.0, 180.0],
    keys: &[("F", Minor), ("G", Minor), ("A", Dorian)],
    progressions: &[
        ("i-VI-VII-i", Minor, &["driving", "dark"]),
        ("i7-IV7", Dorian, &["liquid", "uplifting"]),
        ("i-III-VII-iv", Minor, &["emotional", "liquid"]),
    ],
};
