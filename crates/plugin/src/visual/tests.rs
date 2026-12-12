use std::sync::Arc;

use super::*;

#[test]
fn the_tap_keeps_the_latest_frames_in_order() {
    let tap = Arc::new(VisualTap::default());
    let left: Vec<f32> = (0..TAP_FRAMES + 10).map(|i| i as f32).collect();
    let right: Vec<f32> = left.iter().map(|v| -v).collect();
    tap.write(&left[..5], &right[..5]);
    let (mut l, mut r) = (Vec::new(), Vec::new());
    tap.snapshot(100, &mut l, &mut r);
    assert_eq!(l, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(r[4], -4.0);
    tap.write(&left[5..], &right[5..]);
    assert_eq!(tap.frames_written(), TAP_FRAMES + 10);
    tap.snapshot(3, &mut l, &mut r);
    let last = (TAP_FRAMES + 9) as f32;
    assert_eq!(l, vec![last - 2.0, last - 1.0, last]);
    tap.snapshot(usize::MAX, &mut l, &mut r);
    assert_eq!(l.len(), TAP_FRAMES);
    assert_eq!(l[0], 10.0);
}

#[test]
fn levels_round_trip() {
    let tap = VisualTap::default();
    let levels = Levels {
        peak: [0.5, 0.25],
        rms: [0.3, 0.1],
    };
    tap.set_levels(levels);
    assert_eq!(tap.levels(), levels);
}

#[test]
fn a_sine_peaks_in_its_band_near_zero_db() {
    let rate = 48_000;
    let hz = 1_000.0_f32;
    let samples: Vec<f32> = (0..FFT_SIZE)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin())
        .collect();
    let mut analyzer = SpectrumAnalyzer::default();
    let mut bands = Vec::new();
    analyzer.analyze(&samples, rate, 64, &mut bands);
    assert_eq!(bands.len(), 64);
    let (loudest, level) =
        bands.iter().enumerate().fold(
            (0, f32::MIN),
            |best, (i, v)| if *v > best.1 { (i, *v) } else { best },
        );
    let ratio = (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ) as f32;
    let centre = SPECTRUM_MIN_HZ as f32 * ratio.powf((loudest as f32 + 0.5) / 64.0);
    assert!(
        (centre / hz).log2().abs() < 0.25,
        "band {loudest} at {centre} Hz"
    );
    assert!(level > -3.0 && level < 1.0, "{level} dB");
    analyzer.analyze(&[0.0; 16], rate, 8, &mut bands);
    assert!(bands.iter().all(|band| *band == SILENCE_DB));
}
