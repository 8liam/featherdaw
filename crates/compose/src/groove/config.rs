//! Drum tables. One character per step: `X` accent, `x` hit, `o` ghost,
//! `.` rest.

use super::types::DrumLane::{self, *};

pub(super) const ACCENT: (char, f32) = ('X', 1.0);
pub(super) const HIT: (char, f32) = ('x', 0.75);
pub(super) const GHOST: (char, f32) = ('o', 0.4);
/// Share of a step that full swing delays by.
pub(super) const SWING_STEP_SHARE: f32 = 0.5;

pub(super) struct GrooveData {
    pub swing: f32,
    pub lanes: &'static [(DrumLane, &'static str)],
}

pub(super) const LOFI: GrooveData = GrooveData {
    swing: 0.6,
    lanes: &[
        (Kick, "X......x..x....."),
        (Snare, "....X.......X..o"),
        (ClosedHat, "x.o.x.o.x.o.x.o."),
        (Perc, "...........o...."),
    ],
};

pub(super) const TRAP: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X......x..x....."),
        (Snare, "........X......."),
        (Clap, "........X......."),
        (ClosedHat, "x.x.x.x.x.x.xxxx"),
        (OpenHat, "..............x."),
    ],
};

pub(super) const HOUSE: GrooveData = GrooveData {
    swing: 0.15,
    lanes: &[
        (Kick, "X...X...X...X..."),
        (Clap, "....X.......X..."),
        (ClosedHat, "xo.oxo.oxo.oxo.o"),
        (OpenHat, "..x...x...x...x."),
    ],
};

pub(super) const TECHNO: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X...X...X...X..."),
        (Clap, "....x.......x..."),
        (ClosedHat, "oooooooooooooooo"),
        (OpenHat, "..X...X...X...X."),
        (Perc, "...x..x....x..x."),
    ],
};

pub(super) const DRILL: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X.....x...x....."),
        (Snare, "........X.....x."),
        (ClosedHat, "x..x..x.x..x..x."),
        (OpenHat, "..........x....."),
        (Perc, "...o.......o...."),
    ],
};

pub(super) const POP: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X.......X.x....."),
        (Snare, "....X.......X..."),
        (ClosedHat, "X.x.X.x.X.x.X.x."),
    ],
};

pub(super) const CINEMATIC: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X.....o.X......."),
        (Snare, "............X.oo"),
        (Perc, "x.ox.ox.x.ox.oxx"),
    ],
};

pub(super) const AMBIENT: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "x..............."),
        (ClosedHat, "....o.......o..."),
        (Perc, "..........o....."),
    ],
};

pub(super) const RNB: GrooveData = GrooveData {
    swing: 0.45,
    lanes: &[
        (Kick, "X......x.x......"),
        (Snare, "....X.......X..."),
        (ClosedHat, "xoxoxoxoxoxoxoxo"),
        (Perc, ".......o.......o"),
    ],
};

pub(super) const DNB: GrooveData = GrooveData {
    swing: 0.0,
    lanes: &[
        (Kick, "X.........X....."),
        (Snare, "....X..o.o..X..o"),
        (ClosedHat, "x.x.x.x.x.x.x.x."),
        (OpenHat, "..............x."),
    ],
};
