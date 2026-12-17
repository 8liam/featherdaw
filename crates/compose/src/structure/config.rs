//! Section templates: kind, bars, energy at start and end, parts, and for
//! some genres a bass rhythm and arrangement moves.

use crate::melody::BassRhythm;

use super::types::Element::{self, *};
use super::types::MoveKind::{self, *};
use super::types::SectionKind::{self, *};

/// Sixteenth steps in a 4/4 bar, the grid moves are written in.
const BAR: u32 = crate::feel::STEPS_PER_BAR;
/// Steps in half a 4/4 bar.
const HALF_BAR: u32 = BAR / 2;
/// Steps in half a beat.
const HALF_BEAT: u32 = 2;

/// A move: kind, bar from the section start, step in that bar, length in
/// steps.
pub(super) type Move = (MoveKind, u32, u32, u32);

pub(super) struct Template {
    pub kind: SectionKind,
    pub bars: u32,
    pub energy: (f32, f32),
    pub elements: &'static [Element],
    pub bass: Option<BassRhythm>,
    pub moves: &'static [Move],
}

const fn t(
    kind: SectionKind,
    bars: u32,
    start: f32,
    end: f32,
    elements: &'static [Element],
) -> Template {
    Template {
        kind,
        bars,
        energy: (start, end),
        elements,
        bass: None,
        moves: &[],
    }
}

impl Template {
    const fn bass(self, rhythm: BassRhythm) -> Self {
        Self {
            bass: Some(rhythm),
            ..self
        }
    }

    const fn moves(self, moves: &'static [Move]) -> Self {
        Self { moves, ..self }
    }
}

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
    t(Intro, 4, 0.2, 0.3, SOFT),
    t(Verse, 16, 0.45, 0.55, GROOVE),
    t(Build, 4, 0.55, 0.75, LIFT),
    t(Chorus, 8, 0.85, 0.9, FULL),
    t(Verse, 16, 0.5, 0.6, GROOVE),
    t(Build, 4, 0.6, 0.8, LIFT),
    t(Chorus, 8, 0.9, 0.95, FULL),
    t(Break, 8, 0.4, 0.5, SOFT),
    t(Chorus, 8, 0.95, 1.0, FULL),
    t(Outro, 4, 0.5, 0.2, PADS),
];

/// Trap, drill and similar beats: hook first.
pub(super) const BEAT: &[Template] = &[
    t(Intro, 4, 0.2, 0.35, SOFT),
    t(Chorus, 8, 0.85, 0.85, FULL),
    t(Verse, 16, 0.6, 0.65, GROOVE),
    t(Chorus, 8, 0.9, 0.9, FULL),
    t(Verse, 16, 0.6, 0.7, GROOVE),
    t(Chorus, 8, 0.95, 0.95, FULL),
    t(Outro, 4, 0.5, 0.2, SOFT),
];

/// Club tracks with builds and drops.
pub(super) const CLUB: &[Template] = &[
    t(Intro, 16, 0.25, 0.45, TOOLS),
    t(Break, 8, 0.35, 0.45, SOFT),
    t(Build, 8, 0.5, 0.85, LIFT),
    t(Drop, 16, 1.0, 1.0, FULL),
    t(Break, 16, 0.35, 0.45, SOFT),
    t(Build, 8, 0.5, 0.9, LIFT),
    t(Drop, 16, 1.0, 1.0, FULL),
    t(Outro, 16, 0.5, 0.2, TOOLS),
];

/// Techno: long layers, small contrasts.
pub(super) const TECHNO: &[Template] = &[
    t(Intro, 16, 0.3, 0.5, TOOLS),
    t(Verse, 32, 0.55, 0.7, TOOLS_FULL),
    t(Break, 8, 0.4, 0.45, PADS),
    t(Build, 8, 0.5, 0.85, LIFT),
    t(Drop, 32, 0.9, 1.0, PEAK_TOOLS),
    t(Outro, 16, 0.55, 0.25, TOOLS),
];

/// Scores: one long rise and a release.
pub(super) const SCORE: &[Template] = &[
    t(Intro, 8, 0.1, 0.25, PADS),
    t(Verse, 16, 0.25, 0.45, SOFT),
    t(Build, 8, 0.5, 0.85, LIFT),
    t(Chorus, 16, 0.9, 1.0, FULL),
    t(Break, 8, 0.35, 0.3, SOFT),
    t(Outro, 8, 0.3, 0.05, PADS),
];

/// Ambient: slow swells.
pub(super) const DRIFT: &[Template] = &[
    t(Intro, 8, 0.1, 0.2, PADS),
    t(Verse, 16, 0.2, 0.35, SOFT),
    t(Build, 8, 0.35, 0.5, &[Chords, Melody, Arp, Riser]),
    t(
        Chorus,
        16,
        0.5,
        0.55,
        &[Chords, Melody, Arp, Bass, Percussion],
    ),
    t(Outro, 16, 0.3, 0.05, PADS),
];

const JERK_VERSE: &[Element] = &[Drums, Bass, Chords, Melody];

/// Jerk and UK jerk: about 1.5 minutes at 190 BPM, shaped by cuts. Synth bass
/// stabs in the verse, 808 in the hooks, a half-beat melody mute into the
/// first drop, a half-bar drum cut at bar 16, a one-bar pause at the end of
/// the first hook, a drumless low-passed bridge, a four-on-the-floor clap
/// switch-up and a drumless outro.
pub(super) const JERK: &[Template] = &[
    t(Intro, 4, 0.2, 0.35, SOFT).moves(&[(MelodyMute, 3, BAR - HALF_BEAT, HALF_BEAT)]),
    t(Verse, 16, 0.6, 0.7, JERK_VERSE)
        .bass(BassRhythm::Stabs)
        .moves(&[(DrumCut, 15, HALF_BAR, HALF_BAR)]),
    t(Chorus, 16, 0.85, 0.9, FULL)
        .bass(BassRhythm::Glide808)
        .moves(&[(Pause, 15, 0, BAR)]),
    t(Break, 8, 0.4, 0.45, SOFT).moves(&[(Underwater, 0, 0, 8 * BAR)]),
    t(Chorus, 16, 0.9, 0.95, FULL)
        .bass(BassRhythm::Glide808)
        .moves(&[(ClapSwitch, 8, 0, 8 * BAR)]),
    t(Outro, 8, 0.45, 0.2, SOFT),
];

/// Rage: hook first, cut into the hooks, a short drumless break.
pub(super) const RAGE: &[Template] = &[
    t(Intro, 4, 0.2, 0.35, SOFT).moves(&[(MelodyMute, 3, BAR - HALF_BEAT, HALF_BEAT)]),
    t(Chorus, 16, 0.85, 0.9, FULL).moves(&[(DrumCut, 15, HALF_BAR, HALF_BAR)]),
    t(Verse, 16, 0.6, 0.7, GROOVE).moves(&[(DrumCut, 15, HALF_BAR, HALF_BAR)]),
    t(Chorus, 16, 0.9, 0.95, FULL),
    t(Break, 4, 0.4, 0.45, SOFT).moves(&[(Underwater, 0, 0, 4 * BAR)]),
    t(Chorus, 8, 0.95, 1.0, FULL),
    t(Outro, 4, 0.5, 0.2, SOFT),
];

/// Jersey club: about 2 minutes, short builds into drops with a drum cut.
pub(super) const JERSEY: &[Template] = &[
    t(Intro, 8, 0.25, 0.45, TOOLS),
    t(Build, 4, 0.5, 0.85, LIFT).moves(&[(DrumCut, 3, HALF_BAR, HALF_BAR)]),
    t(Drop, 16, 1.0, 1.0, FULL),
    t(Break, 8, 0.35, 0.45, SOFT),
    t(Build, 4, 0.5, 0.9, LIFT).moves(&[(DrumCut, 3, HALF_BAR, HALF_BAR)]),
    t(Drop, 16, 1.0, 1.0, FULL),
    t(Outro, 8, 0.5, 0.2, TOOLS),
];
