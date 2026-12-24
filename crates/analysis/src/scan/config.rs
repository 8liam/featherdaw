//! Numbers behind the loudness map.

/// Bands of a map, a third of an octave each.
pub const SCAN_BANDS: usize = 30;
/// Centre of the lowest band, in Hz. The highest sits near 20 kHz.
pub const SCAN_LOWEST_HZ: f32 = 25.0;
/// Bands per octave.
pub const SCAN_BANDS_PER_OCTAVE: f32 = 3.0;
/// Window length of the transform, in seconds. Long enough to tell a kick's
/// 50 Hz from an 808's 40 Hz.
pub(super) const FRAME_SECS: f32 = 0.09;
/// Frames per window.
pub(super) const HOP_FRACTION: usize = 4;
/// A frame counts as sounding within this many dB of the loudest one.
pub const SOUNDING_DROP_DB: f32 = 40.0;
/// Power that reads as silence.
pub(super) const POWER_FLOOR: f32 = 1e-12;
/// Window of the gain comparison, in seconds: longer than a limiter's look
/// ahead, shorter than a kick.
pub(super) const DIP_FRAME_SECS: f32 = 0.03;
/// Share of the windows that count as the deepest.
pub(super) const DIP_PERCENTILE: f32 = 0.05;
