//! The multisample-style waves, built from formulas once per process. Each
//! wave has an attack spectrum and a body spectrum; a note starts on the
//! attack table and morphs to the body over the wave's morph time, the way a
//! sampled note changes colour after its onset. Every table is stored in
//! `TABLE_BANDS` band-limited copies, each with half the harmonics of the one
//! below, and a note reads the richest copy that stays under Nyquist.

use std::f64::consts::TAU;
use std::sync::OnceLock;

use super::config::{TABLE_BANDS, TABLE_HARMONICS, TABLE_NYQUIST, TABLE_SIZE, TABLE_WAVES};

/// Harmonic amplitude of harmonic `n` (from 1).
type Spectrum = fn(f64) -> f64;

/// One generated wave: attack and body spectra, the morph time in
/// milliseconds and how much noise "chiff" opens the note.
pub(super) struct WaveSpec {
    attack: Spectrum,
    body: Spectrum,
    pub(super) morph_ms: f64,
    pub(super) chiff: f64,
}

fn bump(n: f64, centre: f64, width: f64) -> f64 {
    (-((n - centre) / width).powi(2)).exp()
}

/// Wave specs in `WAVE_LABELS` order from `WAVE_FIRST_TABLE`.
pub(super) const SPECS: [WaveSpec; TABLE_WAVES] = [
    // Tine: a bright metallic bark near the 7th harmonic over a nearly pure body.
    WaveSpec {
        attack: |n| n.powf(-1.2) * f64::from(n <= 3.0) + 0.6 * bump(n, 7.0, 1.2),
        body: |n| match n as usize {
            1 => 1.0,
            2 => 0.22,
            3 => 0.08,
            _ => 0.0,
        },
        morph_ms: 260.0,
        chiff: 0.08,
    },
    // Bell: strong upper partials that ring down to a hollow octave body.
    WaveSpec {
        attack: |n| match n as usize {
            1 => 0.6,
            2 => 0.9,
            3 => 0.5,
            5 => 0.7,
            8 => 0.55,
            11 => 0.35,
            15 => 0.25,
            _ => 0.0,
        },
        body: |n| match n as usize {
            1 => 1.0,
            2 => 0.55,
            4 => 0.3,
            6 => 0.12,
            _ => 0.0,
        },
        morph_ms: 1_400.0,
        chiff: 0.0,
    },
    // Organ: drawbar harmonics with a short key click.
    WaveSpec {
        attack: |n| organ(n) + 0.12 * f64::from((10.0..=20.0).contains(&n)),
        body: organ,
        morph_ms: 25.0,
        chiff: 0.05,
    },
    // Strings: a soft bow attack that opens into a saw with a body resonance.
    WaveSpec {
        attack: |n| n.powf(-2.0),
        body: |n| n.recip() * (1.0 + 0.6 * bump(n, 6.0, 2.5)),
        morph_ms: 320.0,
        chiff: 0.0,
    },
    // Choir: an "oo" onset that opens to an "ah" with two harmonic formants.
    WaveSpec {
        attack: |n| bump(n, 1.5, 1.0),
        body: |n| 0.5 * bump(n, 1.0, 0.8) + bump(n, 3.0, 1.2) + 0.45 * bump(n, 9.0, 2.0),
        morph_ms: 420.0,
        chiff: 0.0,
    },
    // Brass: dark at the lip buzz, brightening as the note blooms.
    WaveSpec {
        attack: |n| n.powf(-2.2),
        body: |n| n.powf(-0.9),
        morph_ms: 90.0,
        chiff: 0.12,
    },
    // Pluck: bright at the pick, dark as it rings.
    WaveSpec {
        attack: |n| n.powf(-0.7),
        body: |n| n.powf(-2.6),
        morph_ms: 160.0,
        chiff: 0.25,
    },
    // Sine body: a pure sine under a short second-harmonic click.
    WaveSpec {
        attack: |n| match n as usize {
            1 => 1.0,
            2 => 0.5,
            3 => 0.25,
            _ => 0.0,
        },
        body: |n| f64::from(n == 1.0),
        morph_ms: 40.0,
        chiff: 0.0,
    },
    // Bass: a round finger bass whose upper harmonics fade.
    WaveSpec {
        attack: |n| n.powf(-1.2) * f64::from(n <= 24.0),
        body: |n| n.powf(-2.0) * f64::from(n <= 12.0),
        morph_ms: 220.0,
        chiff: 0.08,
    },
];

fn organ(n: f64) -> f64 {
    match n as usize {
        1 => 1.0,
        2 => 0.8,
        3 => 0.6,
        4 => 0.5,
        6 => 0.3,
        8 => 0.35,
        _ => 0.0,
    }
}

/// Every generated table: wave, attack or body, band, then samples.
pub(super) struct WaveBank {
    samples: Vec<f32>,
}

const PHASES: usize = 2;

impl WaveBank {
    fn build() -> Self {
        let mut samples = vec![0.0; TABLE_WAVES * PHASES * TABLE_BANDS * TABLE_SIZE];
        let mut table = vec![0.0_f64; TABLE_SIZE];
        for (wave, spec) in SPECS.iter().enumerate() {
            for (phase, spectrum) in [spec.attack, spec.body].into_iter().enumerate() {
                for band in 0..TABLE_BANDS {
                    let harmonics = TABLE_HARMONICS >> band;
                    table.fill(0.0);
                    for n in 1..=harmonics {
                        let amp = spectrum(n as f64);
                        if amp == 0.0 {
                            continue;
                        }
                        // Alternate signs keep the peak low for rich spectra.
                        let sign = if n % 2 == 0 { -1.0 } else { 1.0 };
                        for (index, sample) in table.iter_mut().enumerate() {
                            let x = (index * n % TABLE_SIZE) as f64 / TABLE_SIZE as f64;
                            *sample += sign * amp * (x * TAU).sin();
                        }
                    }
                    let peak = table.iter().fold(0.0_f64, |peak, x| peak.max(x.abs()));
                    let scale = if peak > 0.0 { 1.0 / peak } else { 0.0 };
                    let start = Self::offset(wave, phase, band);
                    for (out, value) in samples[start..start + TABLE_SIZE].iter_mut().zip(&table) {
                        *out = (value * scale) as f32;
                    }
                }
            }
        }
        Self { samples }
    }

    fn offset(wave: usize, phase: usize, band: usize) -> usize {
        ((wave * PHASES + phase) * TABLE_BANDS + band) * TABLE_SIZE
    }

    /// The band to read for a phase increment of `step` cycles per frame.
    pub(super) fn band(step: f64) -> usize {
        let mut band = 0;
        while band + 1 < TABLE_BANDS && (TABLE_HARMONICS >> band) as f64 * step > TABLE_NYQUIST {
            band += 1;
        }
        band
    }

    /// The attack and body values of `wave` at `phase` (0 to 1), linearly
    /// interpolated.
    pub(super) fn read(&self, wave: usize, band: usize, phase: f64) -> (f64, f64) {
        let position = phase.rem_euclid(1.0) * TABLE_SIZE as f64;
        let index = (position as usize).min(TABLE_SIZE - 1);
        let next = (index + 1) % TABLE_SIZE;
        let frac = position - index as f64;
        let at = |phase: usize| {
            let table = &self.samples[Self::offset(wave, phase, band)..][..TABLE_SIZE];
            let a = f64::from(table[index]);
            a + (f64::from(table[next]) - a) * frac
        };
        (at(0), at(1))
    }
}

/// The shared bank, built on first use. Call off the audio thread.
pub(super) fn bank() -> &'static WaveBank {
    static BANK: OnceLock<WaveBank> = OnceLock::new();
    BANK.get_or_init(WaveBank::build)
}
