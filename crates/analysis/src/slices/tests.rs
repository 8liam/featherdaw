use super::config::MAX_SLICES;
use super::{SliceMode, slice_points, transient_frames};

const RATE: u32 = 44_100;

/// Decaying noise clicks at `times` seconds, over `secs` of silence.
fn clicks(times: &[f64], secs: f64) -> Vec<f32> {
    let mut samples = vec![0.0_f32; (secs * f64::from(RATE)) as usize];
    let mut state = 7_u32;
    for time in times {
        let start = (time * f64::from(RATE)).round() as usize;
        for offset in 0..(0.01 * f64::from(RATE)) as usize {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = state as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let decay = (-(offset as f32) / (0.002 * RATE as f32)).exp();
            if let Some(slot) = samples.get_mut(start + offset) {
                *slot = 0.8 * decay * noise;
            }
        }
    }
    samples
}

#[test]
fn click_train_transients_land_within_five_ms() {
    // Uneven spacing, so a grid could not pass by luck.
    let times = [0.0, 0.25, 0.61, 0.9, 1.3, 1.37, 1.8, 2.2];
    let found = transient_frames(&clicks(&times, 2.6), RATE).unwrap();
    assert_eq!(found.len(), times.len(), "found {found:?}");
    for (frame, time) in found.iter().zip(times) {
        let error_ms = (*frame as f64 / f64::from(RATE) - time).abs() * 1000.0;
        assert!(
            error_ms <= 5.0,
            "click at {time}s found {error_ms:.2} ms away"
        );
    }
}

#[test]
fn grid_mode_cuts_equal_parts() {
    let points = slice_points(&vec![0.1; 1600], RATE, SliceMode::Grid { slices: 8 }).unwrap();
    assert_eq!(points.starts, vec![0, 200, 400, 600, 800, 1000, 1200, 1400]);
    assert_eq!(points.frames, 1600);
    let capped = slice_points(&vec![0.1; 1600], RATE, SliceMode::Grid { slices: 999 }).unwrap();
    assert_eq!(capped.starts.len(), MAX_SLICES);
}

#[test]
fn silence_still_gives_one_slice() {
    let points = slice_points(&vec![0.0; 4410], RATE, SliceMode::Onsets).unwrap();
    assert_eq!(points.starts, vec![0]);
    assert!(slice_points(&[], RATE, SliceMode::Onsets).is_err());
    assert!(slice_points(&[0.0], 0, SliceMode::Onsets).is_err());
}
