//! Original built-in patches, synthesized in memory on first use so Atlas
//! plays with an empty library. Looped patches hold one band-limited cycle
//! per octave; one-shot patches render a short note per root key.

use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

use super::config::*;
use super::patch::{EnvSpec, LoopMode, Patch, Region, SampleData};
use crate::builtin::instrument::{Noise, hz};

/// The built-in patch called `name`, generated once per process.
pub(super) fn builtin(name: &str) -> Option<Arc<Patch>> {
    static CACHE: [OnceLock<Arc<Patch>>; ATLAS_BUILTIN_PATCHES.len()] =
        [const { OnceLock::new() }; ATLAS_BUILTIN_PATCHES.len()];
    let index = ATLAS_BUILTIN_PATCHES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))?;
    let name = ATLAS_BUILTIN_PATCHES[index];
    Some(
        CACHE[index]
            .get_or_init(|| Arc::new(generate(name)))
            .clone(),
    )
}

fn generate(name: &str) -> Patch {
    match name {
        SOFT_PAD => cycles(
            |harmonic, _| 1.0 / harmonic,
            EnvSpec {
                attack: 0.45,
                decay: 0.8,
                sustain: 0.85,
                release: 1.1,
                ..EnvSpec::default()
            },
        ),
        ROUND_BASS => cycles(
            |harmonic, _| match harmonic as u32 {
                1 => 1.0,
                2 => 0.45,
                3 => 0.18,
                _ => 0.0,
            },
            EnvSpec {
                attack: 0.004,
                decay: 0.35,
                sustain: 0.7,
                release: 0.12,
                ..EnvSpec::default()
            },
        ),
        DRAWBAR_ORGAN => cycles(
            |harmonic, _| match harmonic as u32 {
                1 => 0.8,
                2 => 0.6,
                3 => 0.5,
                4 => 0.4,
                6 => 0.25,
                8 => 0.2,
                _ => 0.0,
            },
            EnvSpec {
                attack: 0.006,
                release: 0.06,
                ..EnvSpec::default()
            },
        ),
        AIR_CHOIR => cycles(
            choir,
            EnvSpec {
                attack: 0.35,
                sustain: 1.0,
                release: 0.9,
                ..EnvSpec::default()
            },
        ),
        BREATH_FLUTE => cycles(
            |harmonic, _| match harmonic as u32 {
                1 => 1.0,
                2 => 0.22,
                3 => 0.1,
                4 => 0.04,
                _ => 0.0,
            },
            EnvSpec {
                attack: 0.06,
                release: 0.22,
                ..EnvSpec::default()
            },
        ),
        NYLON_PLUCK => one_shots(pluck),
        MUSIC_BOX => {
            one_shots(|frequency, frames| partials(&MUSIC_BOX_PARTIALS, frequency, frames))
        }
        TUBULAR_BELL => {
            one_shots(|frequency, frames| partials(&TUBULAR_PARTIALS, frequency, frames))
        }
        TINE_EP => one_shots(tine),
        _ => one_shots(glass),
    }
}

/// A looped patch from harmonic amplitudes, one cycle per octave with the
/// harmonics that stay under Nyquist up to the top of that octave.
/// `amplitude` takes the harmonic number and the octave's centre pitch in
/// hertz, so a patch can shape a fixed formant.
fn cycles(amplitude: impl Fn(f64, f64) -> f64, env: EnvSpec) -> Patch {
    let mut samples = Vec::with_capacity(CYCLE_ROOTS.len());
    let mut regions = Vec::with_capacity(CYCLE_ROOTS.len());
    for (index, &root) in CYCLE_ROOTS.iter().enumerate() {
        let top = hz(f64::from(root) + 12.0);
        let limit = ((BUILTIN_RATE * 0.45) / top).floor().max(1.0) as usize;
        let centre = hz(f64::from(root) + 6.0);
        let mut frames: Vec<f32> = (0..CYCLE_FRAMES)
            .map(|n| {
                let phase = n as f64 / CYCLE_FRAMES as f64;
                (1..=limit)
                    .map(|h| {
                        let h = h as f64;
                        amplitude(h, centre) * (TAU * h * phase).sin()
                    })
                    .sum::<f64>() as f32
            })
            .collect();
        normalize(&mut frames);
        // One cycle of CYCLE_FRAMES at BUILTIN_RATE has this pitch.
        let cycle_hz = BUILTIN_RATE / CYCLE_FRAMES as f64;
        let semis = 12.0 * (hz(f64::from(root)) / cycle_hz).log2();
        samples.push(Arc::new(SampleData::Mono {
            rate: BUILTIN_RATE,
            frames,
        }));
        let lokey = if index == 0 { 0 } else { root };
        let hikey = CYCLE_ROOTS
            .get(index + 1)
            .map_or(MAX_KEY, |next| next.saturating_sub(1));
        regions.push(Region {
            sample: index,
            lokey,
            hikey,
            keycenter: root,
            // The stored cycle sounds at `cycle_hz`; retune it to the root.
            tune: semis * CENTS,
            loop_mode: LoopMode::Continuous,
            loop_start: 0,
            loop_end: CYCLE_FRAMES,
            end: CYCLE_FRAMES,
            env,
            ..Region::default()
        });
    }
    Patch { samples, regions }
}

/// A one-shot patch rendered by `voice(frequency, frames)` at each root.
fn one_shots(voice: impl Fn(f64, usize) -> Vec<f32>) -> Patch {
    let length = (ONE_SHOT_SECONDS * BUILTIN_RATE) as usize;
    let mut samples = Vec::with_capacity(ONE_SHOT_ROOTS.len());
    let mut regions = Vec::with_capacity(ONE_SHOT_ROOTS.len());
    for (index, &root) in ONE_SHOT_ROOTS.iter().enumerate() {
        let mut frames = voice(hz(f64::from(root)), length);
        normalize(&mut frames);
        samples.push(Arc::new(SampleData::Mono {
            rate: BUILTIN_RATE,
            frames,
        }));
        let lokey = if index == 0 {
            0
        } else {
            root.saturating_sub(5)
        };
        let hikey = ONE_SHOT_ROOTS
            .get(index + 1)
            .map_or(MAX_KEY, |next| next.saturating_sub(6));
        regions.push(Region {
            sample: index,
            lokey,
            hikey,
            keycenter: root,
            end: length,
            env: EnvSpec {
                attack: 0.002,
                release: 0.35,
                ..EnvSpec::default()
            },
            ..Region::default()
        });
    }
    Patch { samples, regions }
}

/// A bright, decaying two-operator bell.
fn glass(frequency: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            let t = n as f64 / BUILTIN_RATE;
            let index = 2.2 * (-t * 3.0).exp();
            let modulator = (TAU * frequency * 3.5 * t).sin();
            let carrier = (TAU * frequency * t + index * modulator).sin();
            let partial = 0.25 * (TAU * frequency * 2.0 * t).sin() * (-t * 5.0).exp();
            ((carrier + partial) * (-t * 2.2).exp()) as f32
        })
        .collect()
}

/// An "ah" vowel: each harmonic weighted by how close it falls to a formant,
/// with a gentle tilt so low harmonics carry the pitch.
fn choir(harmonic: f64, fundamental: f64) -> f64 {
    let frequency = harmonic * fundamental;
    let formants: f64 = CHOIR_FORMANTS
        .iter()
        .map(|&(centre, width, weight)| weight * (-((frequency - centre) / width).powi(2)).exp())
        .sum();
    (CHOIR_FLOOR + formants) / harmonic.sqrt()
}

/// A struck bar or bell: decaying sine partials at fixed ratios, skipping
/// any above Nyquist.
fn partials(table: &[(f64, f64, f64)], frequency: f64, frames: usize) -> Vec<f32> {
    let nyquist = BUILTIN_RATE * 0.45;
    (0..frames)
        .map(|n| {
            let t = n as f64 / BUILTIN_RATE;
            table
                .iter()
                .filter(|(ratio, ..)| ratio * frequency < nyquist)
                .map(|&(ratio, level, decay)| {
                    level * (TAU * frequency * ratio * t).sin() * (-t * decay).exp()
                })
                .sum::<f64>() as f32
        })
        .collect()
}

/// An electric piano tine: a sine carrier with a decaying 1:1 modulator for
/// the bark and a short high partial for the strike.
fn tine(frequency: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            let t = n as f64 / BUILTIN_RATE;
            let index = 1.3 * (-t * 5.0).exp() + 0.15;
            let carrier = (TAU * frequency * t + index * (TAU * frequency * t).sin()).sin();
            let strike = if frequency * 14.0 < BUILTIN_RATE * 0.45 {
                0.12 * (TAU * frequency * 14.0 * t).sin() * (-t * 45.0).exp()
            } else {
                0.0
            };
            ((carrier + strike) * (-t * 1.1).exp()) as f32
        })
        .collect()
}

/// A plucked string by delay-line averaging.
fn pluck(frequency: f64, frames: usize) -> Vec<f32> {
    let period = (BUILTIN_RATE / frequency).round().max(2.0) as usize;
    let mut noise = Noise::seeded(period as u32);
    let mut line: Vec<f64> = (0..period).map(|_| noise.next()).collect();
    let mut out = Vec::with_capacity(frames);
    let mut previous = 0.0;
    for n in 0..frames {
        let index = n % period;
        let current = line[index];
        line[index] = 0.996 * 0.5 * (current + previous);
        previous = current;
        out.push(current as f32);
    }
    out
}

fn normalize(frames: &mut [f32]) {
    let peak = frames.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    if peak > 0.0 {
        let gain = 0.8 / peak;
        for sample in frames {
            *sample *= gain;
        }
    }
}
