#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test helpers"
)]

//! Synthesized audio for the integration tests.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

pub const RATE: u32 = 22_050;

/// Writes mono 16-bit samples and returns the path.
pub fn write(dir: &Path, name: &str, samples: &[f32]) -> PathBuf {
    let path = dir.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for sample in samples {
        writer
            .write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    path
}

fn hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

/// A finished "track": a sustained major chord on `tonic` (0 = C) with a
/// bass root, plus a click on every beat at `bpm`. No silence anywhere.
pub fn track(dir: &Path, name: &str, bpm: f32, tonic: u8, secs: f32) -> PathBuf {
    let frames = (secs * RATE as f32) as usize;
    let root = 60.0 + f32::from(tonic);
    let voices = [
        (root - 24.0, 0.18),
        (root, 0.12),
        (root + 4.0, 0.1),
        (root + 7.0, 0.1),
    ];
    let beat = 60.0 / bpm;
    let edge = 0.01 * RATE as f32;
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            let t = frame as f32 / RATE as f32;
            let chord: f32 = voices
                .iter()
                .map(|(midi, gain)| (t * hz(*midi) * TAU).sin() * gain)
                .sum();
            let since = t % beat;
            let click = (since * 2_000.0 * TAU).sin() * 0.35 * (-since * 60.0).exp();
            let fade = (frame as f32 / edge)
                .min((frames - frame) as f32 / edge)
                .min(1.0);
            (chord + click) * fade
        })
        .collect();
    write(dir, name, &samples)
}

/// A decaying low sine, like a kick.
pub fn kick(dir: &Path) -> PathBuf {
    let frames = (0.3 * RATE as f32) as usize;
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            let t = frame as f32 / RATE as f32;
            (t * 60.0 * TAU).sin() * 0.95 * (-t * 10.0).exp()
        })
        .collect();
    write(dir, "kick.wav", &samples)
}

/// A short noise burst, like a hat.
pub fn hat(dir: &Path) -> PathBuf {
    let frames = (0.05 * RATE as f32) as usize;
    let mut state = 0x1234_5678_u32;
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (state >> 8) as f32 / (1 << 23) as f32 - 1.0;
            noise * 0.9 * (1.0 - frame as f32 / frames as f32)
        })
        .collect();
    write(dir, "hat.wav", &samples)
}

/// A plucked tone.
pub fn tone(dir: &Path) -> PathBuf {
    let frames = (0.4 * RATE as f32) as usize;
    let samples: Vec<f32> = (0..frames)
        .map(|frame| {
            let t = frame as f32 / RATE as f32;
            (t * 440.0 * TAU).sin() * 0.9 * (-t * 4.0).exp()
        })
        .collect();
    write(dir, "tone.wav", &samples)
}
