//! Test signals and checks shared by the mastering effect tests.

use std::time::{Duration, Instant};

use crate::builtin::test_support::{Rig, SAMPLE_RATE, db, noise, peak, rms};
use crate::preset::factory_presets;
use crate::registry::{ProcessorFactory, Registry};

/// Frames between drum hits.
const HIT_SPACING: usize = 6_000;
/// Decay rate of a hit, per second.
const HIT_DECAY: f32 = 30.0;
/// Pitch of a hit in Hz.
const HIT_FREQ: f32 = 180.0;
/// Seconds of noise the CPU check renders.
const CPU_SECONDS: usize = 2;
/// Share of real time a debug build may spend. Generous, since other
/// tests run in parallel; release builds are about 20 times faster.
const DEBUG_BUDGET: f64 = 0.75;
const RELEASE_BUDGET: f64 = 0.1;

/// Decaying tone bursts with sharp attacks, like a drum loop.
pub(in crate::builtin) fn hits(amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            let t = (n % HIT_SPACING) as f32 / SAMPLE_RATE as f32;
            amp * (std::f32::consts::TAU * HIT_FREQ * t).sin() * (-t * HIT_DECAY).exp()
        })
        .collect()
}

/// Frames per loud or quiet section of `sections`.
const SECTION: usize = 12_000;
/// Level of the quiet sections against the loud ones.
const QUIET_SHARE: f32 = 0.1;
/// Pitch of `sections` in Hz.
const SECTION_FREQ: f32 = 220.0;

/// A tone that switches between `amp` and a tenth of it (20 dB lower)
/// every `SECTION` frames, loud first.
pub(in crate::builtin) fn sections(amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| {
            let level = if (n / SECTION).is_multiple_of(2) {
                amp
            } else {
                amp * QUIET_SHARE
            };
            let t = n as f32 / SAMPLE_RATE as f32;
            level * (std::f32::consts::TAU * SECTION_FREQ * t).sin()
        })
        .collect()
}

/// Level of the loud sections of `sections` over the quiet ones, in dB,
/// from the middle half of each section so short latencies do not matter.
pub(in crate::builtin) fn contrast_db(samples: &[f32]) -> f32 {
    let middle = |index: usize| {
        let start = index * SECTION + SECTION / 4;
        rms(&samples[start..start + SECTION / 2])
    };
    let sections = samples.len() / SECTION;
    let (loud, quiet): (Vec<usize>, Vec<usize>) = (0..sections).partition(|i| i.is_multiple_of(2));
    let level = |indices: Vec<usize>| {
        db(indices.iter().map(|i| middle(*i)).sum::<f32>() / indices.len().max(1) as f32)
    };
    level(loud) - level(quiet)
}

/// Peak over RMS in dB.
pub(in crate::builtin) fn crest_db(samples: &[f32]) -> f32 {
    db(peak(samples)) - db(rms(samples))
}

/// Renders `CPU_SECONDS` of stereo noise and checks the time against the
/// budget for this build.
pub(in crate::builtin) fn assert_within_cpu_budget(rig: &mut Rig) {
    let frames = SAMPLE_RATE as usize * CPU_SECONDS;
    let left = noise(0.8, frames, 21);
    let right = noise(0.8, frames, 22);
    let start = Instant::now();
    rig.run(&left, &right);
    let elapsed = start.elapsed();
    let share = if cfg!(debug_assertions) {
        DEBUG_BUDGET
    } else {
        RELEASE_BUDGET
    };
    let budget = Duration::from_secs_f64(CPU_SECONDS as f64 * share);
    assert!(
        elapsed < budget,
        "{elapsed:?} for {CPU_SECONDS} s, budget {budget:?}"
    );
}

/// Number of factory presets for `factory`'s processor.
pub(in crate::builtin) fn preset_count(factory: &dyn ProcessorFactory) -> usize {
    let id = factory.info().id.as_str().to_owned();
    factory_presets(&Registry::with_builtins())
        .expect("factory presets build")
        .iter()
        .filter(|(entry, _)| entry.processor == id)
        .count()
}

/// Index of the largest magnitude.
pub(in crate::builtin) fn loudest_frame(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .fold((0, 0.0_f32), |best, (n, s)| {
            if s.abs() > best.1 { (n, s.abs()) } else { best }
        })
        .0
}

/// Most frames the peak of an impulse may trail the reported latency, for
/// effects whose crossover allpasses smear it.
const ALLPASS_SMEAR: usize = 2;

/// Checks that an impulse at `at` comes out no earlier than `at + latency`
/// and peaks within `ALLPASS_SMEAR` frames of it.
pub(in crate::builtin) fn assert_impulse_latency(output: &[f32], at: usize, latency: usize) {
    let early = peak(&output[..at + latency]);
    assert!(early == 0.0, "output {early} before the reported latency");
    let loudest = loudest_frame(output);
    assert!(
        (at + latency..=at + latency + ALLPASS_SMEAR).contains(&loudest),
        "peak at {loudest}, expected {} plus up to {ALLPASS_SMEAR}",
        at + latency
    );
}
