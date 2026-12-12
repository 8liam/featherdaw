//! Synthesized test signals. Nothing here touches the disk except `write_wav`.

#![allow(dead_code)]

use std::f32::consts::TAU;
use std::path::Path;

pub const RATE: u32 = 44_100;

/// Deterministic xorshift noise in -1..1.
pub struct Noise(u64);

impl Noise {
    pub fn new(seed: u64) -> Noise {
        Noise(seed.max(1))
    }

    pub fn next_sample(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }
}

/// Short decaying noise clicks every beat.
pub fn click_track(bpm: f32, secs: f32) -> Vec<f32> {
    let mut samples = vec![0.0; (secs * RATE as f32) as usize];
    let period = 60.0 / bpm * RATE as f32;
    let click_len = (0.01 * RATE as f32) as usize;
    let mut noise = Noise::new(7);
    let mut beat = 0.0_f32;
    while (beat as usize) < samples.len() {
        let start = beat.round() as usize;
        for offset in 0..click_len {
            if let Some(slot) = samples.get_mut(start + offset) {
                let decay = (-(offset as f32) / (0.002 * RATE as f32)).exp();
                *slot = 0.8 * decay * noise.next_sample();
            }
        }
        beat += period;
    }
    samples
}

/// Sum of sines at `freqs`, normalized, with short fades.
pub fn chord(freqs: &[f32], secs: f32) -> Vec<f32> {
    let len = (secs * RATE as f32) as usize;
    let fade = (0.01 * RATE as f32) as usize;
    (0..len)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            let sum: f32 = freqs.iter().map(|freq| (TAU * freq * t).sin()).sum();
            let gain = (index.min(len - 1 - index) as f32 / fade as f32).min(1.0);
            0.5 * gain * sum / freqs.len() as f32
        })
        .collect()
}

/// Low sine with a fast exponential decay and a slight pitch drop.
pub fn kick(secs: f32) -> Vec<f32> {
    let len = (secs * RATE as f32) as usize;
    let mut phase = 0.0_f32;
    (0..len)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            let freq = 50.0 + 60.0 * (-t / 0.03).exp();
            phase += TAU * freq / RATE as f32;
            0.9 * (-t / 0.08).exp() * phase.sin()
        })
        .collect()
}

/// White noise with an exponential decay of time constant `tau` seconds.
pub fn noise_burst(secs: f32, tau: f32) -> Vec<f32> {
    let mut noise = Noise::new(42);
    (0..(secs * RATE as f32) as usize)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            0.7 * (-t / tau).exp() * noise.next_sample()
        })
        .collect()
}

/// Writes 16-bit mono PCM.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for sample in samples {
        writer.write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)?;
    }
    writer.finalize()
}
