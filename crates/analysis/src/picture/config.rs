//! Sizes and colors of the drawn views.

/// Width of the plot in pixels, without the labels.
pub(super) const PLOT_WIDTH: usize = 1_200;
/// Height of the waveform strip of one panel.
pub(super) const WAVE_HEIGHT: usize = 90;
/// Height of the spectrogram of one panel.
pub(super) const SPECTRUM_HEIGHT: usize = 360;
/// Space left of the plot for frequency labels.
pub(super) const MARGIN_LEFT: usize = 48;
/// Space right of the plot.
pub(super) const MARGIN_RIGHT: usize = 8;
/// Height of a panel's title line.
pub(super) const TITLE_HEIGHT: usize = 22;
/// Height of the time axis.
pub(super) const AXIS_HEIGHT: usize = 20;
/// Lowest frequency drawn, in Hz.
pub(super) const LOW_HZ: f32 = 30.0;
/// Highest frequency drawn, in Hz.
pub(super) const HIGH_HZ: f32 = 16_000.0;
/// Frequencies with a line and a label.
pub(super) const FREQUENCY_MARKS: [(f32, &str); 9] = [
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1_000.0, "1K"),
    (2_000.0, "2K"),
    (5_000.0, "5K"),
    (10_000.0, "10K"),
    (15_000.0, "15K"),
];
/// Range from black to the brightest color, in dB under the loudest point.
pub(super) const RANGE_DB: f32 = 75.0;
/// Extra dB per octave above 1 kHz, so quiet highs stay visible.
pub(super) const TILT_DB_PER_OCTAVE: f32 = 3.0;
/// Most lines on the time axis.
pub(super) const TIME_MARKS_MAX: usize = 16;
/// Line spacings of the time axis in seconds, or bars when they are known.
pub(super) const TIME_STEPS: [f64; 16] = [
    0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0,
];
/// Shortest transform window, in seconds, for close-up views.
pub(super) const WINDOW_SHORT_SECS: f32 = 0.02;
/// Longest transform window, in seconds, for whole songs.
pub(super) const WINDOW_LONG_SECS: f32 = 0.09;
/// Views up to this long, in seconds, use the short window.
pub(super) const CLOSE_UP_SECS: f64 = 6.0;
/// Color stops from silence to the loudest point.
pub(super) const COLOR_STOPS: [[u8; 3]; 6] = [
    [0, 0, 4],
    [58, 15, 110],
    [140, 41, 129],
    [222, 73, 104],
    [254, 159, 109],
    [252, 253, 191],
];
pub(super) const BACKGROUND: [u8; 3] = [18, 18, 22];
pub(super) const TEXT: [u8; 3] = [230, 230, 235];
pub(super) const GRID: [u8; 3] = [120, 120, 135];
pub(super) const WAVE: [u8; 3] = [110, 200, 255];
pub(super) const CLIPPED: [u8; 3] = [255, 70, 70];
pub(super) const SECTION: [u8; 3] = [120, 255, 140];
/// How much of a grid line covers what is under it.
pub(super) const GRID_ALPHA: f32 = 0.35;
/// A sample this large draws the waveform column in the clip color.
pub(super) const CLIP_LEVEL: f32 = 0.999;
/// Pixels per font dot.
pub(super) const FONT_SCALE: usize = 2;
