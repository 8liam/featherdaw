//! Builds and reads the map.

use std::ops::Range;

use super::config::{
    FRAME_SECS, HOP_FRACTION, POWER_FLOOR, SCAN_BANDS, SCAN_BANDS_PER_OCTAVE, SCAN_LOWEST_HZ,
    SOUNDING_DROP_DB,
};
use crate::error::AnalysisError;
use crate::features::{FrameLayout, for_each_frame};

/// Power in each band.
pub type Bands = [f32; SCAN_BANDS];

/// Band powers per frame of the mid (left plus right) and side signals.
#[derive(Debug, Clone, Default)]
pub struct MixScan {
    /// Seconds between frames.
    pub hop_secs: f32,
    /// What both speakers share.
    pub mid: Vec<Bands>,
    /// What differs between them.
    pub side: Vec<Bands>,
}

/// How a part sits against everything else, over the frames it sounds in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Presence {
    /// Share of the part's energy, weighted like the ear hears it, that is
    /// not more than the given margin under the rest in its band and moment.
    pub heard: f32,
    /// The part's level against the rest, in dB, over the counted bands.
    pub over_rest_db: f32,
    /// Share of the frames in which the part sounds.
    pub playing: f32,
}

/// Centre of `band` in Hz.
pub fn band_centre_hz(band: usize) -> f32 {
    SCAN_LOWEST_HZ * 2.0_f32.powf(band as f32 / SCAN_BANDS_PER_OCTAVE)
}

/// Power weight of `hz` on the A curve, 1.0 at 1 kHz.
pub fn ear_weight(hz: f32) -> f32 {
    let f = f64::from(hz).powi(2);
    let response = |f: f64| {
        12_194.0_f64.powi(2) * f * f
            / ((f + 20.6_f64.powi(2))
                * ((f + 107.7_f64.powi(2)) * (f + 737.9_f64.powi(2))).sqrt()
                * (f + 12_194.0_f64.powi(2)))
    };
    (response(f) / response(1_000.0_f64.powi(2))).powi(2) as f32
}

/// The band `hz` falls into.
fn band_of(hz: f32) -> Option<usize> {
    let position = (hz / SCAN_LOWEST_HZ).log2() * SCAN_BANDS_PER_OCTAVE;
    let band = position.round();
    (band >= 0.0 && band < SCAN_BANDS as f32).then_some(band as usize)
}

/// Maps two channels of one length.
pub fn scan(left: &[f32], right: &[f32], sample_rate: u32) -> Result<MixScan, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, FRAME_SECS, HOP_FRACTION);
    let bands: Vec<Option<usize>> = (0..=layout.size / 2)
        .map(|bin| band_of(layout.bin_hz(bin, sample_rate)))
        .collect();
    let map = |samples: &[f32]| {
        let mut frames = Vec::with_capacity(samples.len() / layout.hop + 1);
        for_each_frame(samples, layout, |magnitudes| {
            let mut frame = [0.0_f32; SCAN_BANDS];
            for (magnitude, band) in magnitudes.iter().zip(&bands) {
                if let Some(slot) = band.and_then(|band| frame.get_mut(band)) {
                    *slot += magnitude * magnitude;
                }
            }
            frames.push(frame);
        })
        .map(|()| frames)
    };
    let pairs = || left.iter().zip(right);
    let mid: Vec<f32> = pairs().map(|(l, r)| (l + r) / 2.0).collect();
    let side: Vec<f32> = pairs().map(|(l, r)| (l - r) / 2.0).collect();
    Ok(MixScan {
        hop_secs: layout.hop_secs(sample_rate),
        mid: map(&mid)?,
        side: map(&side)?,
    })
}

fn sum(frames: &[Bands]) -> Bands {
    let mut total = [0.0; SCAN_BANDS];
    for frame in frames {
        for (slot, power) in total.iter_mut().zip(frame) {
            *slot += power;
        }
    }
    total
}

fn between(low_hz: f32, high_hz: f32, band: usize) -> bool {
    (low_hz..high_hz).contains(&band_centre_hz(band))
}

fn decibels(power: f32) -> f32 {
    10.0 * power.max(POWER_FLOOR).log10()
}

impl MixScan {
    /// Frames held.
    pub fn len(&self) -> usize {
        self.mid.len()
    }

    /// Whether there are no frames.
    pub fn is_empty(&self) -> bool {
        self.mid.is_empty()
    }

    /// The frames between two times, cut to what is there.
    pub fn frames(&self, start_secs: f64, end_secs: f64) -> Range<usize> {
        let at = |secs: f64| {
            ((secs / f64::from(self.hop_secs.max(f32::MIN_POSITIVE))).max(0.0) as usize)
                .min(self.len())
        };
        let start = at(start_secs);
        start..at(end_secs).max(start)
    }

    /// Mid and side power of one frame, together.
    fn power(&self, frame: usize) -> Bands {
        let mut total = self.mid.get(frame).copied().unwrap_or([0.0; SCAN_BANDS]);
        if let Some(side) = self.side.get(frame) {
            for (slot, power) in total.iter_mut().zip(side) {
                *slot += power;
            }
        }
        total
    }

    /// Mean power between two frequencies over `frames`, in dB.
    pub fn level_db(&self, frames: Range<usize>, low_hz: f32, high_hz: f32) -> f32 {
        let count = frames.len().max(1) as f32;
        let total: f32 = frames
            .map(|frame| {
                self.power(frame)
                    .iter()
                    .enumerate()
                    .filter(|(band, _)| between(low_hz, high_hz, *band))
                    .map(|(_, power)| power)
                    .sum::<f32>()
            })
            .sum();
        decibels(total / count)
    }

    /// Side against mid power between two frequencies, in dB. Mono is far
    /// below zero, and 0 means as much differs as is shared.
    pub fn width_db(&self, frames: Range<usize>, low_hz: f32, high_hz: f32) -> f32 {
        let total = |map: &[Bands]| -> f32 {
            sum(map.get(frames.clone()).unwrap_or(&[]))
                .iter()
                .enumerate()
                .filter(|(band, _)| between(low_hz, high_hz, *band))
                .map(|(_, power)| power)
                .sum()
        };
        decibels(total(&self.side)) - decibels(total(&self.mid))
    }

    /// A copy that holds only the bands between two frequencies.
    pub fn keep(&self, low_hz: f32, high_hz: f32) -> Self {
        let mut kept = self.clone();
        for frame in kept.mid.iter_mut().chain(&mut kept.side) {
            for (band, power) in frame.iter_mut().enumerate() {
                if !between(low_hz, high_hz, band) {
                    *power = 0.0;
                }
            }
        }
        kept
    }

    /// Adds the power of `other`, frame by frame.
    pub fn add(&mut self, other: &MixScan) {
        if self.is_empty() {
            *self = other.clone();
            return;
        }
        for (own, theirs) in [(&mut self.mid, &other.mid), (&mut self.side, &other.side)] {
            for (frame, extra) in own.iter_mut().zip(theirs) {
                for (slot, power) in frame.iter_mut().zip(extra) {
                    *slot += power;
                }
            }
        }
    }
}

/// How `part` is heard over `rest` in `frames` above `low_hz`. Energy that
/// is up to `margin_db` under the rest still counts as heard. `None` when
/// the part is silent there.
pub fn presence(
    part: &MixScan,
    rest: &MixScan,
    frames: Range<usize>,
    low_hz: f32,
    margin_db: f32,
) -> Option<Presence> {
    let weights: Bands = std::array::from_fn(|band| {
        let hz = band_centre_hz(band);
        if hz >= low_hz { ear_weight(hz) } else { 0.0 }
    });
    let weighted = |scan: &MixScan, frame: usize| -> Bands {
        let mut bands = scan.power(frame);
        for (power, weight) in bands.iter_mut().zip(&weights) {
            *power *= weight;
        }
        bands
    };
    let total = frames.len();
    let own: Vec<(usize, Bands, f32)> = frames
        .map(|frame| {
            let bands = weighted(part, frame);
            (frame, bands, bands.iter().sum())
        })
        .collect();
    let loudest = own.iter().map(|(_, _, sum)| *sum).fold(0.0, f32::max);
    if loudest <= POWER_FLOOR {
        return None;
    }
    let gate = loudest * 10.0_f32.powf(-SOUNDING_DROP_DB / 10.0);
    let margin = 10.0_f32.powf(-margin_db / 10.0);
    let (mut heard, mut energy, mut others, mut playing) = (0.0_f32, 0.0_f32, 0.0_f32, 0_usize);
    for (frame, bands, power) in own.iter().filter(|(_, _, sum)| *sum >= gate) {
        let around = weighted(rest, *frame);
        playing += 1;
        energy += power;
        others += around.iter().sum::<f32>();
        heard += bands
            .iter()
            .zip(&around)
            .filter(|(part, rest)| **part >= **rest * margin)
            .map(|(part, _)| part)
            .sum::<f32>();
    }
    Some(Presence {
        heard: (heard / energy.max(POWER_FLOOR)).clamp(0.0, 1.0),
        over_rest_db: decibels(energy) - decibels(others),
        playing: playing as f32 / total.max(1) as f32,
    })
}
