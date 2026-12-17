//! Drum tables. One character per sixteenth step: `X` accent, `x` hit, `o`
//! ghost, `.` rest. A row longer than one bar spans several bars; every row
//! repeats to fill the requested length.

use super::types::DrumLane::{self, *};

pub(super) const ACCENT: (char, f32) = ('X', 1.0);
pub(super) const HIT: (char, f32) = ('x', 0.78);
pub(super) const GHOST: (char, f32) = ('o', 0.42);
/// Share of a step that full swing delays by.
pub(super) const SWING_STEP_SHARE: f32 = 0.5;
/// Fewest bars a groove needs before fills are written. A shorter pattern
/// loops, so a fill there would play every time.
pub(super) const FILL_MIN_BARS: u32 = 4;
/// A short fill ends every this many bars.
pub(super) const SHORT_FILL_EVERY: u32 = 4;
/// A long fill ends every this many bars, and the next bar opens with a crash.
pub(super) const LONG_FILL_EVERY: u32 = 8;
/// Hat rolls go in every this many bars, on the last bar of each group.
pub(super) const ROLL_EVERY: u32 = 2;
/// Most entries one grid lane may hold.
pub const MAX_GRID_STEPS: usize = 64;
/// Most hits one ratcheted step may split into.
pub const MAX_RATCHET: u8 = 4;
/// Shortest note humanize leaves, in ticks.
pub(super) const HUMANIZE_MIN_LENGTH: u64 = 1;
/// Humanize never pushes a note below this velocity.
pub(super) const HUMANIZE_MIN_VELOCITY: f32 = 0.05;
/// Written strength of a grid step with probability 1; lower probabilities
/// scale down to the ghost strength.
pub(super) const GRID_FULL_SHARE: f32 = 0.9;

/// A lane and its row.
pub(super) type Row = (DrumLane, &'static str);
/// A hat roll: step in the bar and the hits it splits into.
pub(super) type Roll = (u32, u8);

pub(super) struct GrooveData {
    pub swing: f32,
    /// Main patterns; a seed or `variant` picks one.
    pub variants: &'static [&'static [Row]],
    /// Rows written over the last beat of every fourth bar.
    pub short_fill: &'static [Row],
    /// Rows written over the last two beats of every eighth bar.
    pub long_fill: &'static [Row],
    /// Closed hat roll figures; empty when the genre has none.
    pub rolls: &'static [&'static [Roll]],
    /// Most notes one bar may hold, a ratcheted step counting each hit.
    /// Busier bars lose rolls first, then their softest hits outside the
    /// kick. `None` leaves the density as written.
    pub max_hits_per_bar: Option<u32>,
}

/// Lanes a crowded bar thins, first to last. Kicks and crashes stay.
pub(super) const THIN_ORDER: [DrumLane; 5] = [Perc, ClosedHat, OpenHat, Clap, Snare];

/// Jerk's ceiling: 6 to 10 hits a bar at double time.
const JERK_MAX_HITS_PER_BAR: u32 = 10;

pub(super) const LOFI: GrooveData = GrooveData {
    swing: 0.6,
    variants: &[
        &[
            (Kick, "X......x..x.....X.........x..o.."),
            (Snare, "....X..o....X..o....X.......X..."),
            (ClosedHat, "x.o.x.o.x.o.x.o."),
            (Perc, "...........o...."),
        ],
        &[
            (Kick, "X.........X.....X......x.x......"),
            (Snare, "....X.......X.o.....X..o....X..."),
            (ClosedHat, "x.oxx.o.x.oxx.o."),
            (OpenHat, "..............x."),
        ],
    ],
    short_fill: &[(Snare, "X.oo"), (Kick, "..x.")],
    long_fill: &[(Snare, "X..o.oX."), (Kick, "..x...x."), (Perc, ".o..o..o")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const TRAP: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X......x..x.....X.....x...x..x.."),
            (Snare, "........X......."),
            (Clap, "........X......."),
            (ClosedHat, "x.x.x.x.x.x.x.x."),
            (OpenHat, "..............x."),
        ],
        &[
            (Kick, "X.x.......X.....X......x.x......"),
            (Snare, "........X.......o.......X......."),
            (Clap, "........X......."),
            (ClosedHat, "xxx.x.x.x.x.xxx.x.x.x.xxx.x.x.x."),
            (OpenHat, "......x........."),
        ],
    ],
    short_fill: &[(Snare, "..xo")],
    long_fill: &[(Snare, "x.x.xxXX"), (Kick, "X.......")],
    rolls: &[
        &[(14, 2), (15, 2)],
        &[(6, 3), (7, 3)],
        &[(12, 2), (13, 3), (14, 4), (15, 4)],
        &[(10, 3), (11, 3)],
    ],
    max_hits_per_bar: None,
};

pub(super) const HOUSE: GrooveData = GrooveData {
    swing: 0.15,
    variants: &[
        &[
            (Kick, "X...X...X...X..."),
            (Clap, "....X.......X..."),
            (ClosedHat, "xo.oxo.oxo.oxo.o"),
            (OpenHat, "..x...x...x...x."),
            (Perc, ".......o......o."),
        ],
        &[
            (Kick, "X...X...X...X..."),
            (Clap, "....X.......X......oX.......X..."),
            (ClosedHat, "x.xox.xox.xox.xo"),
            (OpenHat, "..x...x...x...x."),
            (Perc, "...o..o....o..o."),
        ],
    ],
    short_fill: &[(Clap, "..oX"), (Perc, "oo..")],
    long_fill: &[(Clap, "X.oXo.XX"), (Perc, "o.o.oooo")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const TECHNO: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X...X...X...X..."),
            (Clap, "....x.......x..."),
            (ClosedHat, "oooooooooooooooo"),
            (OpenHat, "..X...X...X...X."),
            (Perc, "...x..x....x..x."),
        ],
        &[
            (Kick, "X...X...X...X..."),
            (Clap, "....x.......x..o"),
            (ClosedHat, "xoxoxoxoxoxoxoxo"),
            (OpenHat, "..X...X...X...X."),
            (Perc, "x..x..x...x..x.."),
        ],
    ],
    short_fill: &[(Perc, "x.xx")],
    long_fill: &[(Clap, "x.x.xxxx"), (Perc, "..x..x.x")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const DRILL: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.....x...x.....X.......x.x....."),
            (Snare, "........X.....x.....o...X......."),
            (ClosedHat, "x..x..x.x..x..x."),
            (OpenHat, "..........x....."),
            (Perc, "...o.......o...."),
        ],
        &[
            (Kick, "X.......x.x.....X.....x.....x..."),
            (Snare, "........X.......o.....o.X......."),
            (ClosedHat, "x..x..x.x..x.x.x"),
            (OpenHat, "..............x."),
            (Perc, ".o.....o........"),
        ],
    ],
    short_fill: &[(Snare, ".oxo")],
    long_fill: &[(Snare, "x..x.xXX"), (Kick, "X.....x.")],
    rolls: &[&[(13, 3), (14, 3)], &[(7, 2), (15, 3)], &[(11, 4), (12, 3)]],
    max_hits_per_bar: None,
};

pub(super) const POP: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.......X.x....."),
            (Snare, "....X.......X..."),
            (ClosedHat, "X.x.X.x.X.x.X.x."),
            (OpenHat, "..............x."),
        ],
        &[
            (Kick, "X......xX.x.....X.......X.x...x."),
            (Snare, "....X.......X.......X.......X..o"),
            (ClosedHat, "x.xxx.x.x.xxx.x."),
            (Perc, "....x.......x..."),
        ],
    ],
    short_fill: &[(Snare, "x.xx"), (Kick, "x...")],
    long_fill: &[(Snare, "X.x.xxXx"), (Kick, "x...x...")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const CINEMATIC: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.....o.X......."),
            (Snare, "............X.oo"),
            (Perc, "x.ox.ox.x.ox.oxx"),
        ],
        &[
            (Kick, "X.......X.....x.X.......X......."),
            (Snare, "........X..............oX..o.ooo"),
            (Perc, "x.o.x.o.x.oox.o."),
        ],
    ],
    short_fill: &[(Perc, "xxXX")],
    long_fill: &[(Snare, "oo.ooXXX"), (Kick, "X...X...")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const AMBIENT: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "x..............."),
            (ClosedHat, "....o.......o..."),
            (Perc, "..........o....."),
        ],
        &[
            (Kick, "x.........o....."),
            (ClosedHat, "..o.......o....o"),
            (Perc, "......o........."),
        ],
    ],
    short_fill: &[(Perc, "..o.")],
    long_fill: &[(Perc, "o...o.o.")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const RNB: GrooveData = GrooveData {
    swing: 0.45,
    variants: &[
        &[
            (Kick, "X......x.x......X.....x...x....."),
            (Snare, "....X..o....X.......X..o....X..o"),
            (ClosedHat, "xoxoxoxoxoxoxoxo"),
            (Perc, ".......o.......o"),
        ],
        &[
            (Kick, "X..x......x.....X......x.x......"),
            (Snare, "....X......o.X.......o..X......."),
            (ClosedHat, "x.xox.xox.xox.xo"),
            (OpenHat, "......x........."),
        ],
    ],
    short_fill: &[(Snare, "o.xo")],
    long_fill: &[(Snare, "X.o.oxXo"), (Kick, "..x.....")],
    rolls: &[],
    max_hits_per_bar: None,
};

pub(super) const DNB: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.........X.....X.........x....."),
            (Snare, "....X..o.o..X..o....X..o....X..."),
            (ClosedHat, "x.x.x.x.x.x.x.x."),
            (OpenHat, "..............x."),
        ],
        &[
            (Kick, "X.x.......X.....X.........X..x.."),
            (Snare, "....X.o..o..X.o.....X..o.o..X..o"),
            (ClosedHat, "xox.xoxox.x.xox."),
            (OpenHat, "......x........."),
        ],
    ],
    short_fill: &[(Snare, "xoxx")],
    long_fill: &[(Snare, "X.oxo.XX"), (Kick, "..x...x.")],
    rolls: &[],
    max_hits_per_bar: None,
};

/// Jerk at double time: about 9 hits a bar. Snare on beat 3, a ghost before
/// the one every second bar, open hats on 1 and 3, two closed hats, rims on
/// off-beats. The long fill is a half-bar drum cut with a ghost pickup.
pub(super) const JERK: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.........x.....X......x........"),
            (Snare, "........X...............X......o"),
            (OpenHat, "x.......x......."),
            (ClosedHat, "....x.......x..."),
            (Perc, "......o.......x.......x...o....."),
        ],
        &[
            (Kick, "X......x..x.....X.........x....."),
            (Snare, "........X...............X......o"),
            (OpenHat, "x.......x......."),
            (ClosedHat, "......x.......x."),
            (Perc, "..o.......x.......x.......o....."),
        ],
    ],
    short_fill: &[(Snare, "o..o"), (Perc, "..x.")],
    long_fill: &[
        (Kick, "........"),
        (Snare, ".......o"),
        (OpenHat, "........"),
        (ClosedHat, "........"),
        (Perc, "........"),
    ],
    rolls: &[&[(12, 3)], &[], &[(14, 3)], &[]],
    max_hits_per_bar: Some(JERK_MAX_HITS_PER_BAR),
};

/// Plugg: half-time clap and snare on beat 3, eighth hats, long 808 gaps.
pub(super) const PLUGG: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.........x.....X......x.x......"),
            (Snare, "........X......."),
            (Clap, "........X......."),
            (ClosedHat, "x.x.x.x.x.x.x.x."),
            (OpenHat, "..............x."),
        ],
        &[
            (Kick, "X......x........X.........x....."),
            (Snare, "........X...............X.....o."),
            (Clap, "........X......."),
            (ClosedHat, "x.x.x.xxx.x.x.x."),
            (OpenHat, "......x........."),
        ],
    ],
    short_fill: &[(Snare, "..xo")],
    long_fill: &[(Snare, "x.x.xxXX"), (Kick, "X.......")],
    rolls: &[&[(10, 2), (11, 2)], &[(12, 3)], &[]],
    max_hits_per_bar: None,
};

/// Pluggnb: plugg drums, lighter and a touch swung.
pub(super) const PLUGGNB: GrooveData = GrooveData {
    swing: 0.1,
    variants: &[
        &[
            (Kick, "X......x..x.....X.........x....."),
            (Clap, "........X..............oX......."),
            (ClosedHat, "x.x.x.x.x.x.x.x."),
            (OpenHat, "......x........."),
        ],
        &[
            (Kick, "X.........x.....X.....x.....x..."),
            (Clap, "........X......."),
            (ClosedHat, "x.xox.x.x.xox.x."),
            (Perc, "...........o...."),
        ],
    ],
    short_fill: &[(Clap, "..oX"), (Kick, "x...")],
    long_fill: &[(Clap, "X..o.oXo"), (Kick, "..x.....")],
    rolls: &[&[(12, 3)], &[]],
    max_hits_per_bar: None,
};

/// Rage: kick and 808 lead, half-time snare, sparse hats with the odd roll.
pub(super) const RAGE: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.....x...x.....X.x.......x....."),
            (Snare, "........X......."),
            (Clap, "........X......."),
            (ClosedHat, "x...x...x...x..."),
            (OpenHat, "..........x....."),
        ],
        &[
            (Kick, "X.x.......x.....X.....x...x..x.."),
            (Snare, "........X.......o.......X......."),
            (Clap, "........X......."),
            (ClosedHat, "x.....x.x.....x."),
        ],
    ],
    short_fill: &[(Snare, "..xo")],
    long_fill: &[(Snare, "X...X.XX"), (Kick, "X.......")],
    rolls: &[&[(14, 3), (15, 3)], &[], &[(6, 2), (7, 2)]],
    max_hits_per_bar: None,
};

/// Jersey club: the five-kick bounce, claps on 2 and 4, off-beat hats and
/// bed-squeak percussion.
pub(super) const JERSEY_CLUB: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X...X...X..X..X."),
            (Clap, "....X.......X..."),
            (ClosedHat, "..x...x...x...x."),
            (Perc, "...o......o....o"),
        ],
        &[
            (Kick, "X..X..X.X...X..."),
            (Clap, "....X.......X..X"),
            (ClosedHat, "..x...x...x...x."),
            (Perc, ".o.....o...o...."),
        ],
    ],
    short_fill: &[(Kick, "X.XX"), (Clap, "..o.")],
    long_fill: &[(Kick, "X.X.XXXX"), (Clap, "....X.XX")],
    rolls: &[],
    max_hits_per_bar: None,
};

/// UK jerk: sparse jerk bounce at drill tempos with drill-style hats.
pub(super) const UK_JERK: GrooveData = GrooveData {
    swing: 0.0,
    variants: &[
        &[
            (Kick, "X.....x...x.....X.......x......."),
            (Snare, "........X...............X....o.."),
            (ClosedHat, "x.....x...x....."),
            (Perc, "......o........."),
        ],
        &[
            (Kick, "X.......x.x.....X.....x........."),
            (Snare, "........X...............X.....o."),
            (ClosedHat, "x.....x.x......."),
            (OpenHat, "..........x....."),
        ],
    ],
    short_fill: &[(Snare, ".oxo")],
    long_fill: &[(Snare, "x..x.xXX"), (Kick, "X.....x.")],
    rolls: &[&[(13, 3)], &[], &[(7, 2)]],
    max_hits_per_bar: Some(JERK_MAX_HITS_PER_BAR),
};
