//! Equaliser constants.

/// Registry id.
pub const EQ_ID: &str = "openstudio.eq";
/// Menu name.
pub(super) const NAME: &str = "Equalizer";
/// Filter state under this is zeroed after each block, so a silent tail
/// never reaches the f32 output as a denormal.
pub(super) const FLUSH: f64 = 1e-20;

/// What a band does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BandKind {
    HighPass,
    LowShelf,
    Peak,
    HighShelf,
    LowPass,
    BandPass,
    Notch,
}

impl BandKind {
    /// Kinds in `TYPE_LABELS` order.
    pub(super) const ALL: [Self; 7] = [
        Self::HighPass,
        Self::LowShelf,
        Self::Peak,
        Self::HighShelf,
        Self::LowPass,
        Self::BandPass,
        Self::Notch,
    ];

    /// Whether the band's gain control does anything.
    pub(super) const fn has_gain(self) -> bool {
        matches!(self, Self::LowShelf | Self::Peak | Self::HighShelf)
    }

    /// Whether the slope choice applies: cuts and band filters cascade.
    pub(super) const fn has_slope(self) -> bool {
        matches!(
            self,
            Self::HighPass | Self::LowPass | Self::BandPass | Self::Notch
        )
    }

    /// The kind of a type choice value.
    pub(super) fn from_value(value: f64) -> Self {
        let index = value.round().clamp(0.0, (Self::ALL.len() - 1) as f64) as usize;
        Self::ALL[index]
    }

    /// The type choice index of this kind.
    pub(super) fn index(self) -> usize {
        Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0)
    }
}

/// Band type choices, in `BandKind::ALL` order.
pub(super) const TYPE_LABELS: [&str; 7] = [
    "Low cut",
    "Low shelf",
    "Peak",
    "High shelf",
    "High cut",
    "Band-pass",
    "Notch",
];
/// Slope choices: each step adds a 2-pole stage.
pub(super) const SLOPE_LABELS: [&str; 4] = ["12 dB/oct", "24 dB/oct", "36 dB/oct", "48 dB/oct"];
/// Most 2-pole stages a band cascades.
pub(super) const MAX_STAGES: usize = SLOPE_LABELS.len();

/// Starting layout of a band.
pub(super) struct BandSpec {
    pub(super) kind: BandKind,
    pub(super) freq: f64,
    pub(super) q: f64,
    pub(super) on: bool,
}

/// Bands from low to high.
pub(super) const BANDS: [BandSpec; 7] = [
    BandSpec {
        kind: BandKind::HighPass,
        freq: 30.0,
        q: 0.707,
        on: false,
    },
    BandSpec {
        kind: BandKind::LowShelf,
        freq: 120.0,
        q: 0.707,
        on: true,
    },
    BandSpec {
        kind: BandKind::Peak,
        freq: 400.0,
        q: 1.0,
        on: true,
    },
    BandSpec {
        kind: BandKind::Peak,
        freq: 1_500.0,
        q: 1.0,
        on: true,
    },
    BandSpec {
        kind: BandKind::Peak,
        freq: 4_000.0,
        q: 1.0,
        on: true,
    },
    BandSpec {
        kind: BandKind::HighShelf,
        freq: 9_000.0,
        q: 0.707,
        on: true,
    },
    BandSpec {
        kind: BandKind::LowPass,
        freq: 18_000.0,
        q: 0.707,
        on: false,
    },
];

/// Parameter ids of band `b` are `b * BAND_STRIDE + offset`. Saved in
/// projects: never renumber.
pub(super) const BAND_STRIDE: u32 = 10;
pub(super) const FREQ: u32 = 0;
pub(super) const GAIN: u32 = 1;
pub(super) const Q: u32 = 2;
pub(super) const ON: u32 = 3;
pub(super) const TYPE: u32 = 4;
pub(super) const SLOPE: u32 = 5;
/// Output gain.
pub(super) const OUTPUT: u32 = 100;

/// Parameter names per band, in `FREQ`, `GAIN`, `Q`, `ON`, `TYPE`, `SLOPE`
/// order.
macro_rules! names {
    ($band:literal) => {
        [
            concat!($band, " freq"),
            concat!($band, " gain"),
            concat!($band, " Q"),
            concat!($band, " on"),
            concat!($band, " type"),
            concat!($band, " slope"),
        ]
    };
}
pub(super) const BAND_NAMES: [[&str; 6]; 7] = [
    names!("Low cut"),
    names!("Low shelf"),
    names!("Peak 1"),
    names!("Peak 2"),
    names!("Peak 3"),
    names!("High shelf"),
    names!("High cut"),
];
pub(super) const OUTPUT_NAME: &str = "Output";

/// Ranges.
pub(super) const FREQ_RANGE: (f64, f64) = (20.0, 20_000.0);
pub(super) const GAIN_RANGE: (f64, f64) = (-18.0, 18.0);
pub(super) const Q_RANGE: (f64, f64) = (0.1, 10.0);
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const SLOPE_DEFAULT: usize = 0;

/// Points of the response curve in the editor, and the sample rate it is
/// drawn for.
pub(super) const CURVE_POINTS: usize = 128;
pub(super) const CURVE_RATE: f64 = 48_000.0;
