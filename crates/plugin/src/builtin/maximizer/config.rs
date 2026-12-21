//! One-knob maximizer constants.

/// Registry id.
pub const MAXIMIZER_ID: &str = "openstudio.maximizer";
/// Menu name.
pub(super) const NAME: &str = "Loudness Maximizer";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const AMOUNT: u32 = 0;
pub(super) const STYLE: u32 = 1;
pub(super) const CEILING: u32 = 2;

/// Parameter names.
pub(super) const AMOUNT_NAME: &str = "Amount";
pub(super) const STYLE_NAME: &str = "Style";
pub(super) const CEILING_NAME: &str = "Ceiling";

/// Ranges and defaults.
pub(super) const AMOUNT_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const AMOUNT_DEFAULT: f64 = 0.5;
pub(super) const STYLE_DEFAULT: usize = 0;
pub(super) const CEILING_RANGE: (f64, f64) = (-6.0, 0.0);
pub(super) const CEILING_DEFAULT: f64 = -0.3;

/// Bands of the internal split.
pub(super) const BANDS: usize = 3;
/// Lookahead of the band detectors and of the output limiter, in ms.
pub(super) const BAND_LOOKAHEAD_MS: f64 = 1.0;
pub(super) const LIMITER_LOOKAHEAD_MS: f64 = 1.5;
/// Release of the output limiter, in ms.
pub(super) const LIMITER_RELEASE_MS: f64 = 60.0;

/// Share of the gain a band loses on a full-scale signal that is given
/// back after it, so the bands push into the output limiter.
pub(super) const MAKEUP_SHARE: f32 = 1.0;

/// What one style does at full amount. Per-band arrays run low to high.
pub(super) struct Style {
    pub(super) label: &'static str,
    /// The two split points in Hz.
    pub(super) crossovers: [f64; BANDS - 1],
    /// Gain into the bands, in dB.
    pub(super) drive_db: f32,
    pub(super) threshold_db: [f32; BANDS],
    pub(super) ratio: [f32; BANDS],
    pub(super) attack_ms: [f64; BANDS],
    pub(super) release_ms: [f64; BANDS],
    /// Gain after each band, in dB.
    pub(super) tilt_db: [f32; BANDS],
}

/// The styles, in menu order.
pub(super) const STYLES: [Style; 4] = [
    Style {
        label: "Smooth",
        crossovers: [200.0, 3_000.0],
        drive_db: 6.0,
        threshold_db: [-18.0, -16.0, -18.0],
        ratio: [2.5, 2.0, 2.5],
        attack_ms: [20.0, 10.0, 5.0],
        release_ms: [200.0, 150.0, 120.0],
        tilt_db: [0.0, 0.0, 0.5],
    },
    Style {
        label: "Punch",
        crossovers: [150.0, 2_500.0],
        drive_db: 8.0,
        threshold_db: [-20.0, -14.0, -16.0],
        ratio: [4.0, 2.5, 3.0],
        attack_ms: [30.0, 15.0, 5.0],
        release_ms: [120.0, 100.0, 80.0],
        tilt_db: [1.0, 0.0, 1.0],
    },
    Style {
        label: "Bright",
        crossovers: [250.0, 4_000.0],
        drive_db: 7.0,
        threshold_db: [-16.0, -16.0, -22.0],
        ratio: [2.0, 2.5, 4.0],
        attack_ms: [20.0, 10.0, 2.0],
        release_ms: [200.0, 150.0, 80.0],
        tilt_db: [-0.5, 0.0, 3.0],
    },
    Style {
        label: "Warm",
        crossovers: [300.0, 3_500.0],
        drive_db: 7.0,
        threshold_db: [-22.0, -16.0, -14.0],
        ratio: [4.0, 2.5, 2.0],
        attack_ms: [25.0, 12.0, 6.0],
        release_ms: [250.0, 150.0, 100.0],
        tilt_db: [2.5, 0.5, -1.5],
    },
];

/// Knee of the editor's transfer picture, in dB.
pub(super) const PICTURE_KNEE_DB: f64 = 6.0;
