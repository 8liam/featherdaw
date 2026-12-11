use std::f32::consts::TAU;

use studio_core::SampleBuffer;

use super::time_stretch;

const RATE: u32 = 44_100;

fn sine(frequency: f32, seconds: f32, channels: u16) -> SampleBuffer {
    let frames = (RATE as f32 * seconds) as usize;
    let plane: Vec<f32> = (0..frames)
        .map(|i| (TAU * frequency * i as f32 / RATE as f32).sin() * 0.5)
        .collect();
    let data: Vec<f32> = (0..channels).flat_map(|_| plane.iter().copied()).collect();
    SampleBuffer {
        sample_rate: RATE,
        channels,
        frames,
        data: data.into_boxed_slice(),
    }
}

/// Frequency from rising zero crossings in the middle of the first plane,
/// away from the edges.
fn frequency(buffer: &SampleBuffer) -> f32 {
    let plane = &buffer.data[..buffer.frames];
    let middle = &plane[buffer.frames / 10..buffer.frames * 9 / 10];
    let crossings = middle
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count();
    crossings as f32 * RATE as f32 / middle.len() as f32
}

#[test]
fn stretching_changes_the_length_and_keeps_the_pitch() {
    let source = sine(440.0, 1.0, 1);
    for ratio in [0.5, 0.8, 1.25, 2.0] {
        let stretched = time_stretch(&source, ratio);
        let expected = (source.frames as f64 * ratio).round() as usize;
        assert_eq!(stretched.frames, expected, "ratio {ratio}");
        assert_eq!(stretched.data.len(), expected);
        let found = frequency(&stretched);
        assert!(
            (found - 440.0).abs() < 440.0 * 0.02,
            "ratio {ratio}: {found} Hz"
        );
    }
}

#[test]
fn stretching_keeps_the_level_and_every_channel() {
    let source = sine(220.0, 0.5, 2);
    let stretched = time_stretch(&source, 1.5);
    assert_eq!(stretched.channels, 2);
    assert_eq!(stretched.data.len(), stretched.frames * 2);
    let middle = stretched.frames / 2;
    let peak = |plane: &[f32]| {
        plane[middle..middle + 2000]
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    };
    let (left, right) = stretched.data.split_at(stretched.frames);
    assert!((peak(left) - 0.5).abs() < 0.08, "left peak {}", peak(left));
    assert!((peak(right) - peak(left)).abs() < 1e-6);
}

#[test]
fn empty_audio_stays_empty() {
    let empty = SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames: 0,
        data: Box::new([]),
    };
    assert_eq!(time_stretch(&empty, 2.0).frames, 0);
}
