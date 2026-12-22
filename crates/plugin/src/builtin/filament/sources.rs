//! The generated sounds: each a partial map worked out from a formula, so
//! Filament plays without a file. They are built once and shared.

use std::f64::consts::TAU;
use std::sync::{Arc, LazyLock};

use super::config::*;
use super::map::{GRID, Moment, PartialMap, grid_log_hz};
use crate::builtin::instrument::Noise;

/// The generated sources, in value order.
pub(super) static GENERATED_MAPS: LazyLock<[Arc<PartialMap>; GENERATED]> = LazyLock::new(|| {
    [
        steady(|n| 1.0 / n),
        steady(|n| if n % 2.0 == 1.0 { 1.0 / n } else { 0.0 }),
        reed(),
        choir(),
        voice(),
        struck(BELL, BELL_SECONDS),
        struck(GLASS, GLASS_SECONDS),
        growl(),
        wind(),
    ]
    .map(Arc::new)
});

/// Middle C, and the octaves below it.
const C4: f64 = UNPITCHED_ROOT;
const C3: f64 = C4 / 2.0;
const C2: f64 = C4 / 4.0;

/// A vocal tract resonance: hertz, bandwidth and level.
type Formant = (f64, f64, f64);
type Vowel = [Formant; 5];

const AH: Vowel = [
    (730.0, 90.0, 1.0),
    (1_090.0, 110.0, 0.5),
    (2_440.0, 160.0, 0.18),
    (3_400.0, 250.0, 0.1),
    (4_500.0, 350.0, 0.05),
];
const EE: Vowel = [
    (280.0, 60.0, 1.0),
    (2_250.0, 130.0, 0.35),
    (2_900.0, 170.0, 0.22),
    (3_600.0, 250.0, 0.12),
    (4_700.0, 350.0, 0.05),
];
const EH: Vowel = [
    (530.0, 70.0, 1.0),
    (1_840.0, 120.0, 0.35),
    (2_480.0, 160.0, 0.2),
    (3_500.0, 250.0, 0.1),
    (4_600.0, 350.0, 0.05),
];
const OH: Vowel = [
    (500.0, 70.0, 1.0),
    (880.0, 90.0, 0.45),
    (2_400.0, 160.0, 0.07),
    (3_300.0, 250.0, 0.04),
    (4_400.0, 350.0, 0.02),
];
const OO: Vowel = [
    (320.0, 60.0, 1.0),
    (800.0, 80.0, 0.25),
    (2_250.0, 160.0, 0.04),
    (3_300.0, 250.0, 0.02),
    (4_300.0, 350.0, 0.01),
];

/// The response of `vowel` at `hz`.
fn tract(vowel: &Vowel, hz: f64) -> f64 {
    vowel
        .iter()
        .map(|&(centre, width, level)| {
            let offset = (hz - centre) / width;
            level / (1.0 + offset * offset).sqrt()
        })
        .sum()
}

fn between(a: &Vowel, b: &Vowel, mix: f64) -> Vowel {
    std::array::from_fn(|index| {
        let lerp = |a: f64, b: f64| a + (b - a) * mix;
        (
            lerp(a[index].0, b[index].0),
            lerp(a[index].1, b[index].1),
            lerp(a[index].2, b[index].2),
        )
    })
}

/// The vowel `at` 0 to 1 through a looping sequence of them.
fn sung(vowels: &[Vowel], at: f64) -> Vowel {
    let place = at.rem_euclid(1.0) * vowels.len() as f64;
    let index = (place as usize).min(vowels.len() - 1);
    // Held, then moved quickly to the next.
    let t = place.fract();
    let mix = (((t - 0.5) * 2.0).clamp(0.0, 1.0) * TAU / 2.0).cos();
    between(
        &vowels[index],
        &vowels[(index + 1) % vowels.len()],
        0.5 - 0.5 * mix,
    )
}

/// Whole harmonics, `level(n, hz)` each, over `drift` octaves of melody.
fn harmonics(root: f64, count: usize, drift: f64, level: impl Fn(f64, f64) -> f64) -> Moment {
    let numbers = || (1..=count).map(|n| n as f64);
    Moment {
        pitch: numbers().map(|n| (n.log2() + drift) as f32).collect(),
        amp: numbers()
            .map(|n| level(n, n * root * drift.exp2()) as f32)
            .collect(),
        drift: drift as f32,
        noise: [0.0; GRID],
    }
}

/// Noise with the amplitude per root hertz `level` gives at each hertz.
fn noise(level: impl Fn(f64) -> f64) -> [f32; GRID] {
    std::array::from_fn(|index| level(f64::from(grid_log_hz(index)).exp2()) as f32)
}

/// Sets the loudest moment to the sources' common level, and builds the map.
fn levelled(root: f64, seconds: f64, mut moments: Vec<Moment>) -> PartialMap {
    let power = |moment: &Moment| -> f32 {
        let partials: f32 = moment.amp.iter().map(|amp| amp * amp * 0.5).sum();
        let bands: f32 = moment
            .noise
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                let width = grid_log_hz(index + 1).exp2() - grid_log_hz(index).exp2();
                0.5 * (pair[0] * pair[0] + pair[1] * pair[1]) * width
            })
            .sum();
        partials + bands
    };
    let loudest = moments.iter().map(power).fold(f32::MIN_POSITIVE, f32::max);
    let gain = SOURCE_RMS / loudest.sqrt();
    for moment in &mut moments {
        for level in moment.amp.iter_mut().chain(&mut moment.noise) {
            *level *= gain;
        }
    }
    PartialMap::new(root, seconds, &moments)
}

/// One unchanging spectrum of `level(n)` for harmonic `n`.
fn steady(level: impl Fn(f64) -> f64) -> PartialMap {
    levelled(
        C4,
        1.0,
        vec![harmonics(C4, MAX_PARTIALS, 0.0, |n, _| level(n))],
    )
}

fn reed() -> PartialMap {
    const BODY: f64 = 1_150.0;
    let moment = harmonics(C4, MAX_PARTIALS, 0.0, |n, hz| {
        let odd = if n % 2.0 == 1.0 { 1.0 } else { 0.35 };
        let body = 1.0 + 2.5 / (1.0 + ((hz - BODY) / 420.0).powi(2));
        odd * body / n.powf(1.4)
    });
    levelled(C4, 1.0, vec![moment])
}

const CHOIR_SECONDS: f64 = 8.0;
const CHOIR_MOMENTS: usize = 96;
const VOICE_PARTIALS: usize = 256;

fn choir() -> PartialMap {
    let moments = (0..CHOIR_MOMENTS)
        .map(|index| {
            let at = index as f64 / (CHOIR_MOMENTS - 1) as f64;
            let vowel = sung(&[AH, OH, OO, OH], at);
            let mut moment = harmonics(C3, VOICE_PARTIALS, 0.0, |n, hz| {
                // Many singers: each harmonic swells on its own.
                let swell = 1.0 + 0.3 * (TAU * (at * (1.0 + n % 3.0) + n * 0.618)).sin();
                tract(&vowel, hz) * swell / n.powf(0.75)
            });
            moment.noise = noise(|hz| 6e-4 * tract(&vowel, hz) * (hz / 2_000.0).min(1.0));
            moment
        })
        .collect();
    levelled(C3, CHOIR_SECONDS, moments)
}

const PHRASE_SECONDS: f64 = 4.0;
const PHRASE_MOMENTS: usize = 256;
/// The melody of the phrase, one step per syllable, in semitones.
const MELODY: [f64; 8] = [0.0, 3.0, 5.0, 3.0, -2.0, 0.0, 7.0, 5.0];
/// Share of a syllable its breathy start takes.
const ONSET: f64 = 0.16;

fn voice() -> PartialMap {
    let vowels = [EH, OH, AH, EE, OO, EE, AH, OH];
    let moments = (0..PHRASE_MOMENTS)
        .map(|index| {
            let at = index as f64 / (PHRASE_MOMENTS - 1) as f64;
            let place = (at * MELODY.len() as f64).min(MELODY.len() as f64 - 1e-6);
            let syllable = place as usize;
            let t = place.fract();
            let before = MELODY[(syllable + MELODY.len() - 1) % MELODY.len()];
            let slide = (t / ONSET).min(1.0);
            let vibrato = 0.25 * t * (TAU * 5.5 * at * PHRASE_SECONDS).sin();
            let key = before + (MELODY[syllable] - before) * slide + vibrato;
            let vowel = between(
                &vowels[(syllable + vowels.len() - 1) % vowels.len()],
                &vowels[syllable],
                slide,
            );
            let voiced = slide * ((1.0 - t) * 8.0).min(1.0);
            let mut moment = harmonics(C3, VOICE_PARTIALS, key / SEMITONES, |n, hz| {
                voiced * tract(&vowel, hz) / n.powf(0.6)
            });
            let breath = 4e-4 * voiced;
            let burst = 9e-3 * (1.0 - slide) * (t / 0.03).min(1.0);
            moment.noise = noise(|hz| {
                let hiss = (hz / 5_000.0).powi(2).min(1.0);
                breath * tract(&vowel, hz) + burst * hiss
            });
            moment
        })
        .collect();
    levelled(C3, PHRASE_SECONDS, moments)
}

/// A struck body's partial: its multiple of the root, level and seconds to
/// fall 60 dB.
type Mode = (f64, f64, f64);

const BELL: &[Mode] = &[
    (0.5, 0.45, 6.0),
    (1.0, 0.8, 4.6),
    (1.003, 0.4, 4.4),
    (1.2, 0.6, 3.4),
    (1.5, 0.35, 2.8),
    (2.0, 0.9, 2.4),
    (2.006, 0.4, 2.3),
    (2.67, 0.35, 1.7),
    (3.01, 0.45, 1.5),
    (4.02, 0.4, 1.1),
    (5.35, 0.3, 0.8),
    (6.73, 0.22, 0.6),
    (8.2, 0.16, 0.45),
    (10.4, 0.12, 0.35),
    (13.1, 0.08, 0.25),
];
const BELL_SECONDS: f64 = 6.0;

const GLASS: &[Mode] = &[
    (1.0, 1.0, 3.5),
    (1.002, 0.35, 3.2),
    (2.0, 0.18, 2.6),
    (2.756, 0.4, 2.0),
    (4.0, 0.14, 1.6),
    (5.404, 0.26, 1.1),
    (8.933, 0.16, 0.7),
    (13.34, 0.1, 0.45),
    (18.64, 0.06, 0.3),
];
const GLASS_SECONDS: f64 = 4.0;
/// Moments of a struck sound: close together at first, where it changes
/// fastest, would need uneven steps, so there are simply many.
const STRUCK_MOMENTS: usize = 256;

fn struck(modes: &[Mode], seconds: f64) -> PartialMap {
    let moments = (0..STRUCK_MOMENTS)
        .map(|index| {
            let time = seconds * index as f64 / (STRUCK_MOMENTS - 1) as f64;
            Moment {
                pitch: modes.iter().map(|mode| mode.0.log2() as f32).collect(),
                amp: modes
                    .iter()
                    .map(|mode| (mode.1 * 0.001_f64.powf(time / mode.2)) as f32)
                    .collect(),
                drift: 0.0,
                noise: [0.0; GRID],
            }
        })
        .collect();
    levelled(C4, seconds, moments)
}

const GROWL_SECONDS: f64 = 1.0;
const GROWL_MOMENTS: usize = 64;

fn growl() -> PartialMap {
    let moments = (0..GROWL_MOMENTS)
        .map(|index| {
            let at = index as f64 / (GROWL_MOMENTS - 1) as f64;
            let sweep = 0.5 - 0.5 * (TAU * at).cos();
            let first = 180.0 * 5.0_f64.powf(sweep);
            let second = 900.0 * 3.2_f64.powf(0.5 - 0.5 * (TAU * at + 1.3).cos());
            harmonics(C2, MAX_PARTIALS, 0.0, |n, hz| {
                let peak =
                    |centre: f64, width: f64| 1.0 / (1.0 + ((hz / centre).log2() / width).powi(2));
                (0.25 + 2.2 * peak(first, 0.35) + 1.8 * peak(second, 0.22)) / n.powf(0.9)
            })
        })
        .collect();
    levelled(C2, GROWL_SECONDS, moments)
}

const WIND_SECONDS: f64 = 12.0;
const WIND_MOMENTS: usize = 192;
/// Faint whistling partials in the wind.
const WHISTLES: usize = 6;

fn wind() -> PartialMap {
    let mut random = Noise::seeded(NOISE_SEED);
    let phases: [f64; WHISTLES] = std::array::from_fn(|_| random.next());
    let moments = (0..WIND_MOMENTS)
        .map(|index| {
            let at = index as f64 / (WIND_MOMENTS - 1) as f64;
            // Whole turns only, so the loop has no seam.
            let gust = 0.6 + 0.25 * (TAU * at).sin() + 0.15 * (TAU * (3.0 * at + 0.3)).sin();
            let centre = 420.0 * 2.4_f64.powf(gust + 0.3 * (TAU * 2.0 * at).sin());
            let level = |hz: f64| {
                let near = 1.0 / (1.0 + ((hz / centre).log2() / 0.3).powi(2));
                let hiss = 1.0 / (1.0 + ((hz / 3_500.0).log2() / 1.2).powi(2));
                gust * gust * (near + 0.12 * hiss)
            };
            Moment {
                pitch: phases
                    .iter()
                    .enumerate()
                    .map(|(n, phase)| {
                        let wander = 0.05 * (TAU * (2.0 * at + phase)).sin();
                        ((1.0 + n as f64 * 0.51).log2() + wander) as f32
                    })
                    .collect(),
                amp: phases
                    .iter()
                    .map(|phase| {
                        let swell = (TAU * (3.0 * at + phase)).sin().max(0.0);
                        (1.2 * swell * swell * gust) as f32
                    })
                    .collect(),
                drift: 0.0,
                noise: noise(level),
            }
        })
        .collect();
    levelled(C4, WIND_SECONDS, moments)
}
