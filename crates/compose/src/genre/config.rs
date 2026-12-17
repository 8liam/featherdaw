//! Tempo ranges, keys, progressions, mix targets and production notes per
//! genre.

use crate::theory::ScaleKind::{self, *};

pub(super) struct GenreData {
    /// Minimum, default and maximum.
    pub bpm: [f64; 3],
    pub keys: &'static [(&'static str, ScaleKind)],
    pub progressions: &'static [(&'static str, ScaleKind, &'static [&'static str])],
    /// Integrated loudness of full sections, in LUFS, and whether kick,
    /// snare, clap, 808 and lead vocal stay centered (rap mixes).
    pub mix: (f32, bool),
    /// Arrangement, sound and mix advice beyond the tables.
    pub notes: &'static [&'static str],
}

pub(super) const LOFI: GenreData = GenreData {
    bpm: [60.0, 80.0, 95.0],
    keys: &[("C", Major), ("F", Major), ("D", Dorian), ("A", Minor)],
    progressions: &[
        ("ii7-V7-Imaj7-vi7", Major, &["chill", "jazzy", "warm"]),
        ("Imaj7-iii7-vi7-IVmaj7", Major, &["nostalgic", "dreamy"]),
        ("i9-IV9", Dorian, &["chill", "study", "mellow"]),
    ],
    mix: (-14.0, false),
    notes: &[],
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
    mix: (-10.0, true),
    notes: &[],
};

pub(super) const HOUSE: GenreData = GenreData {
    bpm: [118.0, 124.0, 130.0],
    keys: &[("A", Minor), ("C", Minor), ("F", Dorian), ("G", Major)],
    progressions: &[
        ("i7-iv7", Dorian, &["groovy", "deep"]),
        ("i-VII-VI-VII", Minor, &["driving", "uplifting"]),
        ("ii7-V7-Imaj7", Major, &["soulful", "happy"]),
    ],
    mix: (-9.0, false),
    notes: &[],
};

pub(super) const TECHNO: GenreData = GenreData {
    bpm: [125.0, 132.0, 150.0],
    keys: &[("A", Minor), ("E", Phrygian), ("F", Minor)],
    progressions: &[
        ("i", Minor, &["hypnotic", "driving"]),
        ("i-bII", Phrygian, &["dark", "tense"]),
        ("i-VI", Minor, &["dark", "emotional"]),
    ],
    mix: (-9.0, false),
    notes: &[],
};

pub(super) const DRILL: GenreData = GenreData {
    bpm: [138.0, 142.0, 150.0],
    keys: &[("C#", Minor), ("D", HarmonicMinor), ("F#", Phrygian)],
    progressions: &[
        ("i-VI-iv-V", HarmonicMinor, &["dark", "menacing"]),
        ("i-VI-VII-i", Minor, &["gritty", "cold"]),
        ("i-bII-i-vii", Phrygian, &["eerie", "tense"]),
    ],
    mix: (-10.0, true),
    notes: &[],
};

pub(super) const POP: GenreData = GenreData {
    bpm: [90.0, 115.0, 130.0],
    keys: &[("C", Major), ("G", Major), ("D", Major), ("A", Minor)],
    progressions: &[
        ("I-V-vi-IV", Major, &["happy", "uplifting", "anthemic"]),
        ("vi-IV-I-V", Major, &["emotional", "hopeful"]),
        ("I-vi-IV-V", Major, &["nostalgic", "sweet"]),
    ],
    mix: (-10.0, false),
    notes: &[],
};

pub(super) const CINEMATIC: GenreData = GenreData {
    bpm: [60.0, 90.0, 120.0],
    keys: &[("D", Minor), ("C", Minor), ("E", Minor), ("F", Lydian)],
    progressions: &[
        ("i-VI-III-VII", Minor, &["epic", "heroic"]),
        ("i-iv-VI-V", HarmonicMinor, &["tense", "dramatic"]),
        ("I-II-I", Lydian, &["wonder", "dreamy"]),
    ],
    mix: (-16.0, false),
    notes: &[],
};

pub(super) const AMBIENT: GenreData = GenreData {
    bpm: [60.0, 70.0, 90.0],
    keys: &[("C", Lydian), ("D", Dorian), ("A", Minor)],
    progressions: &[
        ("Imaj7-II", Lydian, &["airy", "dreamy"]),
        ("i9-IV", Dorian, &["calm", "spacious"]),
        ("Isus2-IVsus2", Major, &["calm", "meditative"]),
    ],
    mix: (-18.0, false),
    notes: &[],
};

pub(super) const RNB: GenreData = GenreData {
    bpm: [60.0, 75.0, 100.0],
    keys: &[("F", Major), ("Bb", Major), ("G", Minor), ("Eb", Dorian)],
    progressions: &[
        ("IVmaj7-iii7-vi7", Major, &["smooth", "sensual"]),
        ("ii9-V9-Imaj9", Major, &["warm", "jazzy"]),
        ("i9-iv9-VImaj7-V7", Minor, &["moody", "late-night"]),
    ],
    mix: (-12.0, false),
    notes: &[],
};

pub(super) const DNB: GenreData = GenreData {
    bpm: [165.0, 174.0, 180.0],
    keys: &[("F", Minor), ("G", Minor), ("A", Dorian)],
    progressions: &[
        ("i-VI-VII-i", Minor, &["driving", "dark"]),
        ("i7-IV7", Dorian, &["liquid", "uplifting"]),
        ("i-III-VII-iv", Minor, &["emotional", "liquid"]),
    ],
    mix: (-9.0, false),
    notes: &[],
};

pub(super) const JERK: GenreData = GenreData {
    bpm: [160.0, 190.0, 200.0],
    keys: &[("C#", Minor), ("F#", Minor), ("A", Minor), ("E", Dorian)],
    progressions: &[
        ("i-VI-III-VII", Minor, &["dreamy", "bouncy"]),
        ("Imaj7-iii7-vi7-IVmaj7", Major, &["nostalgic", "glossy"]),
        ("i7-IV7", Dorian, &["hypnotic", "bouncy"]),
    ],
    mix: (-10.5, true),
    notes: &[
        "Melody first: the lead or bell hook is the loudest part after the 808.",
        "Drums stay sparse: 6 to 10 hits a bar at double time, snare or snap on beat 3.",
        "Bass alternates by section: synth or organ stabs without an 808, then 808 and a tight kick on the roots.",
        "Arrangement moves come from cuts: a half-bar drum cut, a one-bar pause, a drumless low-passed bridge and a drumless outro. About 1.5 minutes.",
        "Ear candy only at turnarounds.",
        "Chords: high-pass near 200 Hz, chorus and a light bitcrush. Lead: high sine or pluck with a dotted-eighth ping-pong delay.",
        "Kit samples are hot: faders around 0.3 to 0.5 into a gentle master limiter, -10 to -11 LUFS in full sections.",
    ],
};

pub(super) const PLUGG: GenreData = GenreData {
    bpm: [140.0, 150.0, 165.0],
    keys: &[("C", Major), ("F", Major), ("A", Minor), ("E", Minor)],
    progressions: &[
        ("I-V-vi-IV", Major, &["dreamy", "happy", "bouncy"]),
        ("vi-IV-I-V", Major, &["nostalgic", "dreamy"]),
        ("i-VI-III-VII", Minor, &["sad", "dreamy"]),
    ],
    mix: (-11.0, true),
    notes: &[
        "Half-time bounce: clap on beat 3, a sparse kick and long sliding 808s.",
        "Soft bells, keys and plucks carry the melody; keep the high end airy.",
        "Drop the drums for a bar before each hook.",
    ],
};

pub(super) const PLUGGNB: GenreData = GenreData {
    bpm: [140.0, 150.0, 165.0],
    keys: &[("F", Major), ("Bb", Major), ("G", Minor), ("Eb", Major)],
    progressions: &[
        ("ii9-V9-Imaj9", Major, &["smooth", "romantic"]),
        ("IVmaj7-iii7-vi7", Major, &["sad", "romantic", "dreamy"]),
        ("i9-iv9-VImaj7-V7", Minor, &["moody", "late-night"]),
    ],
    mix: (-11.5, true),
    notes: &[
        "Plugg drums under R&B chords: 7ths and 9ths, Rhodes or soft pads.",
        "Lighter 808 than plugg, more room for vocals.",
    ],
};

pub(super) const RAGE: GenreData = GenreData {
    bpm: [140.0, 160.0, 170.0],
    keys: &[("C#", Minor), ("F", Minor), ("G#", Minor), ("D", Phrygian)],
    progressions: &[
        ("i-VI-III-VII", Minor, &["hype", "euphoric", "epic"]),
        ("i-iv-V-i", HarmonicMinor, &["dark", "aggressive"]),
        ("i-bII-i-bII", Phrygian, &["dark", "aggressive"]),
    ],
    mix: (-10.5, true),
    notes: &[
        "Supersaw lead up front, wide and bright; the drums sit under it.",
        "Distorted 808 that carries the low end; sidechain or trim the kick around it.",
        "Sparse hats: a few eighths and the odd roll, not constant sixteenths.",
        "Drop the drums for the first bars of a hook, then slam back in.",
    ],
};

pub(super) const JERSEY_CLUB: GenreData = GenreData {
    bpm: [130.0, 140.0, 145.0],
    keys: &[("A", Minor), ("C", Minor), ("F", Major), ("G", Major)],
    progressions: &[
        ("i-VI-III-VII", Minor, &["bouncy", "hype"]),
        ("I-V-vi-IV", Major, &["happy", "bouncy"]),
        ("i7-iv7", Dorian, &["groovy"]),
    ],
    mix: (-9.5, true),
    notes: &[
        "The five-kick bounce drives the track; claps and chopped vocal stabs answer it.",
        "Bed squeaks and vocal chops as percussion on the off-beats.",
        "Short and loud: about 2 minutes, with drum cuts before each drop.",
    ],
};

pub(super) const UK_JERK: GenreData = GenreData {
    bpm: [140.0, 150.0, 160.0],
    keys: &[("C#", Minor), ("F#", Minor), ("D", HarmonicMinor)],
    progressions: &[
        ("i-VI-iv-V", HarmonicMinor, &["dark", "bouncy"]),
        ("i-VI-VII-i", Minor, &["gritty", "cold"]),
        ("i-VI-III-VII", Minor, &["dreamy", "bouncy"]),
    ],
    mix: (-10.5, true),
    notes: &[
        "Jerk bounce at UK drill tempos: sparse drums, snare on beat 3, drill-style sliding 808.",
        "Bass alternates between stabs and 808 by section, as in jerk.",
        "Short songs built from cuts and drumless breaks.",
    ],
};
