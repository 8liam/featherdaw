//! Section templates: kind, bars, energy at start and end, parts.

use super::types::Element::{self, *};
use super::types::SectionKind::{self, *};

pub(super) type Template = (SectionKind, u32, f32, f32, &'static [Element]);

const PADS: &[Element] = &[Chords];
const SOFT: &[Element] = &[Chords, Melody];
const GROOVE: &[Element] = &[Drums, Bass, Chords];
const FULL: &[Element] = &[Drums, Percussion, Bass, Chords, Melody];
const LIFT: &[Element] = &[Drums, Chords, Arp, Riser];
const TOOLS: &[Element] = &[Drums, Percussion, Bass];
const TOOLS_FULL: &[Element] = &[Drums, Percussion, Bass, Arp];
const PEAK_TOOLS: &[Element] = &[Drums, Percussion, Bass, Chords, Arp];

/// Verse and chorus songs.
pub(super) const SONG: &[Template] = &[
    (Intro, 4, 0.2, 0.3, SOFT),
    (Verse, 16, 0.45, 0.55, GROOVE),
    (Build, 4, 0.55, 0.75, LIFT),
    (Chorus, 8, 0.85, 0.9, FULL),
    (Verse, 16, 0.5, 0.6, GROOVE),
    (Build, 4, 0.6, 0.8, LIFT),
    (Chorus, 8, 0.9, 0.95, FULL),
    (Break, 8, 0.4, 0.5, SOFT),
    (Chorus, 8, 0.95, 1.0, FULL),
    (Outro, 4, 0.5, 0.2, PADS),
];

/// Trap, drill and similar beats: hook first.
pub(super) const BEAT: &[Template] = &[
    (Intro, 4, 0.2, 0.35, SOFT),
    (Chorus, 8, 0.85, 0.85, FULL),
    (Verse, 16, 0.6, 0.65, GROOVE),
    (Chorus, 8, 0.9, 0.9, FULL),
    (Verse, 16, 0.6, 0.7, GROOVE),
    (Chorus, 8, 0.95, 0.95, FULL),
    (Outro, 4, 0.5, 0.2, SOFT),
];

/// Club tracks with builds and drops.
pub(super) const CLUB: &[Template] = &[
    (Intro, 16, 0.25, 0.45, TOOLS),
    (Break, 8, 0.35, 0.45, SOFT),
    (Build, 8, 0.5, 0.85, LIFT),
    (Drop, 16, 1.0, 1.0, FULL),
    (Break, 16, 0.35, 0.45, SOFT),
    (Build, 8, 0.5, 0.9, LIFT),
    (Drop, 16, 1.0, 1.0, FULL),
    (Outro, 16, 0.5, 0.2, TOOLS),
];

/// Techno: long layers, small contrasts.
pub(super) const TECHNO: &[Template] = &[
    (Intro, 16, 0.3, 0.5, TOOLS),
    (Verse, 32, 0.55, 0.7, TOOLS_FULL),
    (Break, 8, 0.4, 0.45, PADS),
    (Build, 8, 0.5, 0.85, LIFT),
    (Drop, 32, 0.9, 1.0, PEAK_TOOLS),
    (Outro, 16, 0.55, 0.25, TOOLS),
];

/// Scores: one long rise and a release.
pub(super) const SCORE: &[Template] = &[
    (Intro, 8, 0.1, 0.25, PADS),
    (Verse, 16, 0.25, 0.45, SOFT),
    (Build, 8, 0.5, 0.85, LIFT),
    (Chorus, 16, 0.9, 1.0, FULL),
    (Break, 8, 0.35, 0.3, SOFT),
    (Outro, 8, 0.3, 0.05, PADS),
];

/// Ambient: slow swells.
pub(super) const DRIFT: &[Template] = &[
    (Intro, 8, 0.1, 0.2, PADS),
    (Verse, 16, 0.2, 0.35, SOFT),
    (Build, 8, 0.35, 0.5, &[Chords, Melody, Arp, Riser]),
    (
        Chorus,
        16,
        0.5,
        0.55,
        &[Chords, Melody, Arp, Bass, Percussion],
    ),
    (Outro, 16, 0.3, 0.05, PADS),
];
