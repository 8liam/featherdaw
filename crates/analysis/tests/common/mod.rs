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

/// One-pole low-pass at `hz`.
pub fn lowpass(samples: &[f32], hz: f32) -> Vec<f32> {
    let alpha = 1.0 - (-TAU * hz / RATE as f32).exp();
    let mut state = 0.0;
    samples
        .iter()
        .map(|sample| {
            state += alpha * (sample - state);
            state
        })
        .collect()
}

/// One-pole high-pass at `hz`.
pub fn highpass(samples: &[f32], hz: f32) -> Vec<f32> {
    let low = lowpass(samples, hz);
    samples.iter().zip(low).map(|(x, l)| x - l).collect()
}

fn noise(secs: f32, seed: u64) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..(secs * RATE as f32) as usize)
        .map(|_| noise.next_sample())
        .collect()
}

fn decay(samples: &mut [f32], tau: f32, gain: f32) {
    for (index, sample) in samples.iter_mut().enumerate() {
        *sample *= gain * (-(index as f32) / RATE as f32 / tau).exp();
    }
}

/// Rolled-off hat: noise high-passed at 7 kHz, low-passed at 14 kHz, 40 ms decay.
pub fn closed_hat() -> Vec<f32> {
    let mut hat = lowpass(
        &highpass(&highpass(&noise(0.25, 3), 7_000.0), 7_000.0),
        14_000.0,
    );
    decay(&mut hat, 0.03, 2.0);
    hat
}

/// Snare: a 190 Hz body under band-limited noise.
pub fn snare() -> Vec<f32> {
    let mut rattle = lowpass(&highpass(&noise(0.4, 5), 1_500.0), 9_000.0);
    decay(&mut rattle, 0.07, 1.2);
    rattle
        .iter()
        .enumerate()
        .map(|(index, noise)| {
            let t = index as f32 / RATE as f32;
            noise + 0.6 * (-t / 0.05).exp() * (TAU * 190.0 * t).sin()
        })
        .collect()
}

/// Clap: three quick noise bursts band-passed from 900 Hz to `top_hz`, a
/// short tail, no body.
pub fn clap(top_hz: f32) -> Vec<f32> {
    let band = lowpass(
        &lowpass(&highpass(&highpass(&noise(0.4, 9), 900.0), 900.0), top_hz),
        top_hz,
    );
    band.iter()
        .enumerate()
        .map(|(index, sample)| {
            let t = index as f32 / RATE as f32;
            let burst = (0..3)
                .map(|n| {
                    let start = n as f32 * 0.011;
                    if t >= start {
                        (-(t - start) / 0.004).exp()
                    } else {
                        0.0
                    }
                })
                .fold(0.0, f32::max);
            let tail = if t >= 0.022 {
                0.6 * (-(t - 0.022) / 0.06).exp()
            } else {
                0.0
            };
            3.0 * sample * burst.max(tail)
        })
        .collect()
}

/// 808: a glide from `start_hz` to `hz` over 60 ms, then a long decay.
pub fn eight_o_eight(start_hz: f32, hz: f32, secs: f32) -> Vec<f32> {
    let mut phase = 0.0_f32;
    (0..(secs * RATE as f32) as usize)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            let freq = if t < 0.06 {
                start_hz + (hz - start_hz) * t / 0.06
            } else {
                hz
            };
            phase += TAU * freq / RATE as f32;
            0.9 * (-t / 0.6).exp() * phase.sin()
        })
        .collect()
}

/// Noise that swells for `secs` and stops: a riser.
pub fn riser(secs: f32) -> Vec<f32> {
    let len = (secs * RATE as f32) as usize;
    lowpass(&noise(secs, 11), 3_000.0)
        .iter()
        .enumerate()
        .map(|(index, sample)| 2.0 * sample * (index as f32 / len as f32).powi(2))
        .collect()
}

/// Sustained sine with short fades.
pub fn tone(hz: f32, secs: f32) -> Vec<f32> {
    chord(&[hz], secs)
}

/// Sustained sine that fades in over `attack` seconds.
pub fn swelled_tone(hz: f32, secs: f32, attack: f32) -> Vec<f32> {
    tone(hz, secs)
        .into_iter()
        .enumerate()
        .map(|(index, sample)| sample * (index as f32 / RATE as f32 / attack).min(1.0))
        .collect()
}

/// Steady noise low-passed at `hz`, like rain or a low woosh.
pub fn low_noise(hz: f32, secs: f32) -> Vec<f32> {
    let mut rumble = lowpass(&lowpass(&noise(secs, 13), hz), hz);
    decay(&mut rumble, 1_000.0, 2.0);
    rumble
}

/// `notes` sine notes of `each` seconds in a row, with short fades.
pub fn phrase(freqs: &[f32], each: f32) -> Vec<f32> {
    freqs.iter().flat_map(|hz| tone(*hz, each)).collect()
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
