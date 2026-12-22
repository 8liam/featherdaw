//! Tideline constants.

/// Registry id.
pub const TIDELINE_ID: &str = "openstudio.tideline";
/// Menu name.
pub(super) const NAME: &str = "Tideline";

/// Bands of the equaliser.
pub const BANDS: usize = 8;

/// Global parameter ids. Saved in projects: never renumber.
pub(super) const OUTPUT: u32 = 0;
pub(super) const PHASE: u32 = 1;

/// Band parameter `p` of band `b` has id `BAND_BASE + b * BAND_STRIDE + p`.
pub(super) const BAND_BASE: u32 = 100;
pub(super) const BAND_STRIDE: u32 = 20;
pub(super) const ON: u32 = 0;
pub(super) const SHAPE: u32 = 1;
pub(super) const FREQ: u32 = 2;
pub(super) const GAIN: u32 = 3;
pub(super) const Q: u32 = 4;
pub(super) const SLOPE: u32 = 5;
pub(super) const CHANNEL: u32 = 6;
pub(super) const DYNAMICS: u32 = 7;
pub(super) const THRESHOLD: u32 = 8;
pub(super) const RATIO: u32 = 9;
pub(super) const ATTACK: u32 = 10;
pub(super) const RELEASE: u32 = 11;
pub(super) const RANGE: u32 = 12;
pub(super) const KEY: u32 = 13;
/// Parameters per band.
pub(super) const BAND_PARAMS: usize = 14;

pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const PHASE_NAME: &str = "Phase";

/// Parameter names of one band, in id order.
macro_rules! names {
    ($band:literal) => {
        [
            concat!($band, " On"),
            concat!($band, " Shape"),
            concat!($band, " Frequency"),
            concat!($band, " Gain"),
            concat!($band, " Q"),
            concat!($band, " Slope"),
            concat!($band, " Channel"),
            concat!($band, " Dynamics"),
            concat!($band, " Threshold"),
            concat!($band, " Ratio"),
            concat!($band, " Attack"),
            concat!($band, " Release"),
            concat!($band, " Range"),
            concat!($band, " Key"),
        ]
    };
}
pub(super) const BAND_NAMES: [[&str; BAND_PARAMS]; BANDS] = [
    names!("Band 1"),
    names!("Band 2"),
    names!("Band 3"),
    names!("Band 4"),
    names!("Band 5"),
    names!("Band 6"),
    names!("Band 7"),
    names!("Band 8"),
];

/// What a band does to the spectrum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Boost or cut around the frequency.
    Bell,
    /// Boost or cut below the frequency.
    LowShelf,
    /// Boost or cut above the frequency.
    HighShelf,
    /// Remove everything below the frequency.
    LowCut,
    /// Remove everything above the frequency.
    HighCut,
    /// Remove the frequency itself.
    Notch,
}

impl Shape {
    /// Shapes in `SHAPE_LABELS` order.
    const ALL: [Self; 6] = [
        Self::Bell,
        Self::LowShelf,
        Self::HighShelf,
        Self::LowCut,
        Self::HighCut,
        Self::Notch,
    ];

    pub(super) fn from_value(value: f64) -> Self {
        Self::ALL[choice_index(value, Self::ALL.len())]
    }

    pub(super) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|shape| *shape == self)
            .unwrap_or(0)
    }

    /// Whether the band has a gain, and so can be dynamic.
    pub const fn has_gain(self) -> bool {
        matches!(self, Self::Bell | Self::LowShelf | Self::HighShelf)
    }

    /// Whether the slope choice applies.
    pub(super) const fn has_slope(self) -> bool {
        matches!(self, Self::LowCut | Self::HighCut)
    }
}

pub(super) const SHAPE_LABELS: [&str; 6] = [
    "Bell",
    "Low shelf",
    "High shelf",
    "Low cut",
    "High cut",
    "Notch",
];

/// Part of the stereo signal a band works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Left and right alike.
    Stereo,
    /// The sum of both sides.
    Mid,
    /// The difference of both sides.
    Side,
}

impl Channel {
    const ALL: [Self; 3] = [Self::Stereo, Self::Mid, Self::Side];

    pub(super) fn from_value(value: f64) -> Self {
        Self::ALL[choice_index(value, Self::ALL.len())]
    }

    /// Whether the band changes the mid signal, then the side signal.
    pub(super) const fn planes(self) -> [bool; 2] {
        [!matches!(self, Self::Side), !matches!(self, Self::Mid)]
    }
}

pub(super) const CHANNEL_LABELS: [&str; 3] = ["Stereo", "Mid", "Side"];

/// When a band's gain moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dynamics {
    /// Never: a plain EQ band.
    Off,
    /// While the band's level is above the threshold.
    Above,
    /// While it is below the threshold.
    Below,
}

impl Dynamics {
    const ALL: [Self; 3] = [Self::Off, Self::Above, Self::Below];

    pub(super) fn from_value(value: f64) -> Self {
        Self::ALL[choice_index(value, Self::ALL.len())]
    }
}

pub(super) const DYNAMICS_LABELS: [&str; 3] = ["Off", "When above", "When below"];

/// What a band's detector hears.
pub(super) const KEY_LABELS: [&str; 2] = ["Internal", "External"];
pub(super) const KEY_EXTERNAL: usize = 1;

pub(super) const PHASE_LABELS: [&str; 2] = ["Zero latency", "Linear"];
pub(super) const PHASE_LINEAR: usize = 1;

/// Each step adds a 2-pole stage.
pub(super) const SLOPE_LABELS: [&str; 4] = ["12 dB/oct", "24 dB/oct", "36 dB/oct", "48 dB/oct"];
/// Most 2-pole stages a band cascades.
pub(super) const MAX_STAGES: usize = SLOPE_LABELS.len();
pub(super) const SLOPE_DEFAULT: usize = 1;

/// The choice index of a parameter value.
pub(super) fn choice_index(value: f64, count: usize) -> usize {
    value.round().clamp(0.0, (count - 1) as f64) as usize
}

/// Shape and frequency a band starts with.
pub(super) const BAND_DEFAULTS: [(Shape, f64); BANDS] = [
    (Shape::LowShelf, 60.0),
    (Shape::Bell, 150.0),
    (Shape::Bell, 350.0),
    (Shape::Bell, 800.0),
    (Shape::Bell, 1_800.0),
    (Shape::Bell, 3_500.0),
    (Shape::Bell, 7_000.0),
    (Shape::HighShelf, 12_000.0),
];

/// Ranges and defaults.
pub const FREQ_RANGE: (f64, f64) = (20.0, 20_000.0);
pub const GAIN_RANGE: (f64, f64) = (-24.0, 24.0);
pub const Q_RANGE: (f64, f64) = (0.1, 20.0);
pub(super) const Q_BELL: f64 = 1.0;
pub(super) const Q_SHELF: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-80.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -24.0;
pub(super) const RATIO_RANGE: (f64, f64) = (1.0, 20.0);
pub(super) const RATIO_DEFAULT: f64 = 4.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.1, 200.0);
pub(super) const ATTACK_DEFAULT: f64 = 10.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (5.0, 2_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 120.0;
/// Most the dynamics move a band's gain: down when negative, up when positive.
pub(super) const RANGE_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const RANGE_DEFAULT: f64 = -6.0;

/// Width of the soft knee around the threshold, in dB.
pub(super) const KNEE_DB: f32 = 4.0;
/// Detector level of silence, in dBFS.
pub(super) const DETECTOR_FLOOR_DB: f32 = -120.0;
/// Dynamic gain closer to its target than this lands on it, in dB.
pub(super) const GAIN_SNAP_DB: f32 = 1.0e-3;
/// Frames between coefficient updates while a band moves.
pub(super) const CONTROL_FRAMES: usize = 4;
/// Time constant of frequency, gain and Q changes, in ms.
pub(super) const GLIDE_MS: f64 = 5.0;
/// Glides closer to their target than this land on it (dB, Q and octaves).
pub(super) const GLIDE_SNAP: f64 = 1.0e-4;
/// Time a band takes to fade in or out when switched, in ms.
pub(super) const FADE_MS: f64 = 8.0;
/// Filter memory below this is zeroed, so it never goes denormal.
pub(super) const STATE_FLOOR: f64 = 1.0e-24;

/// Highest filter frequency as a share of the sample rate.
pub(super) const MAX_FREQ_RATIO: f64 = 0.49;
/// Highest pole frequency of a matched design, in radians per sample.
pub(super) const MAX_POLE: f64 = 2.8;
/// Highest frequency a matched design is pinned at besides DC and Nyquist,
/// in radians per sample. Closer to Nyquist the fit is ill-conditioned.
pub(super) const MAX_PIN: f64 = 2.0;
/// Keeps the zeros of a matched design inside the unit circle. The narrowest
/// bell at the lowest frequency comes within 3e-10 of 1.
pub(super) const ZERO_MARGIN: f64 = 1.0 - 1.0e-12;

/// Kernel length of the linear-phase path up to `LINEAR_BASE_RATE`, doubled
/// above it. A power of two.
pub(super) const LINEAR_TAPS: usize = 8_192;
pub(super) const LINEAR_BASE_RATE: f64 = 50_000.0;
/// Share of each half of the kernel that tapers off.
pub(super) const LINEAR_TAPER: f64 = 0.5;
/// Frames the linear-phase path renders at once.
pub(super) const LINEAR_HOP: usize = 512;
/// Hops of dynamic gain kept to line it up with the delayed audio. More
/// than the longest kernel's half in hops.
pub(super) const GAIN_HISTORY: usize = 32;

/// Points of a response curve in the editor.
pub(super) const CURVE_POINTS: usize = 256;
/// Sample rate the editor draws for before the processor is prepared.
pub(super) const CURVE_RATE: f64 = 48_000.0;
/// Decibels at the top of the editor's graph; the bottom is its negative.
pub const GRAPH_DB: f64 = 27.0;
