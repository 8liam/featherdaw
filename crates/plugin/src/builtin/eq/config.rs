//! Equaliser constants.

/// Registry id.
pub const EQ_ID: &str = "openstudio.eq";
/// Menu name.
pub(super) const NAME: &str = "Equalizer";

/// What a band does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BandKind {
    HighPass,
    LowShelf,
    Peak,
    HighShelf,
    LowPass,
}

impl BandKind {
    /// Whether the band has a gain control.
    pub(super) const fn has_gain(self) -> bool {
        matches!(self, Self::LowShelf | Self::Peak | Self::HighShelf)
    }
}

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
/// Output gain.
pub(super) const OUTPUT: u32 = 100;

/// Parameter names per band, in `FREQ`, `GAIN`, `Q`, `ON` order.
macro_rules! names {
    ($band:literal) => {
        [
            concat!($band, " freq"),
            concat!($band, " gain"),
            concat!($band, " Q"),
            concat!($band, " on"),
        ]
    };
}
pub(super) const BAND_NAMES: [[&str; 4]; 7] = [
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
