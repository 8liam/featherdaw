//! The two STFT passes the other stages read: a short one for onsets and
//! drums, a long one for pitch classes, band levels and the mean spectrum.
//! Each pass keeps a few numbers per frame, never whole spectra.

use super::config::{
    BAND_EDGES_HZ, CHORD_CHROMA_MAX_HZ, CHORD_CHROMA_MIN_HZ, LEAD_CHROMA_MAX_HZ,
    LEAD_CHROMA_MIN_HZ, LONG_FRAME_SECS, LONG_HOP_FRACTION, LOW_FLUX_LOG_GAIN, NOISY_RISE_FRACTION,
    SHORT_FRAME_SECS, SHORT_HOP_FRACTION,
};
use super::types::BAND_COUNT;
use crate::config::{
    A4_HZ, A4_MIDI, EPSILON, FLUX_LOG_GAIN, FLUX_MAGNITUDE_FLOOR, HIGH_BAND_HZ, LOW_BAND_HZ,
    PITCH_CLASSES, SEMITONES,
};
use crate::error::AnalysisError;
use crate::features::{FrameLayout, for_each_frame};

/// Twelve pitch-class weights, C first.
pub(super) type Chroma = [f32; PITCH_CLASSES];

/// Onset features per short frame. Frame `i` is centred on `i * hop_secs`.
#[derive(Debug, Default)]
pub(super) struct ShortFrames {
    /// Seconds between frames.
    pub hop_secs: f32,
    /// Spectral flux below `LOW_BAND_HZ` (kick, bass), lightly compressed so
    /// quiet low spill from noisy hits stays small.
    pub low: Vec<f32>,
    /// Spectral flux between `LOW_BAND_HZ` and `HIGH_BAND_HZ`.
    pub mid: Vec<f32>,
    /// `mid` times the share of its bins that rose: noise bursts (snare,
    /// clap) keep most of their flux, tonal onsets keep little.
    pub noisy: Vec<f32>,
    /// Spectral flux above `HIGH_BAND_HZ` (hats).
    pub high: Vec<f32>,
    /// Power summed over all bins.
    pub energy: Vec<f32>,
    /// Spectral centroid in Hz.
    pub centroid: Vec<f32>,
}

/// Pitch and band features per long frame. Frame `i` is centred on `i * hop_secs`.
#[derive(Debug, Default)]
pub(super) struct LongFrames {
    /// Seconds between frames.
    pub hop_secs: f32,
    /// Chroma over `CHORD_CHROMA_MIN_HZ..CHORD_CHROMA_MAX_HZ`.
    pub chroma: Vec<Chroma>,
    /// Chroma over `LEAD_CHROMA_MIN_HZ..LEAD_CHROMA_MAX_HZ`.
    pub lead: Vec<Chroma>,
    /// Power per band of `BAND_EDGES_HZ`.
    pub bands: Vec<[f32; BAND_COUNT]>,
    /// Mean power per bin over the whole signal.
    pub mean_power: Vec<f32>,
    /// Width of one bin in Hz.
    pub bin_hz: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FluxBand {
    Low,
    Mid,
    High,
}

/// Short pass: band flux, energy and centroid per frame.
pub(super) fn short_frames(mono: &[f32], sample_rate: u32) -> Result<ShortFrames, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, SHORT_FRAME_SECS, SHORT_HOP_FRACTION);
    let hz: Vec<f32> = (0..=layout.size / 2)
        .map(|bin| layout.bin_hz(bin, sample_rate))
        .collect();
    let bands: Vec<Option<FluxBand>> = hz
        .iter()
        .enumerate()
        .map(|(bin, f)| match bin {
            0 => None,
            _ if *f < LOW_BAND_HZ => Some(FluxBand::Low),
            _ if *f < HIGH_BAND_HZ => Some(FluxBand::Mid),
            _ => Some(FluxBand::High),
        })
        .collect();
    let mid_bins = bands.iter().filter(|b| **b == Some(FluxBand::Mid)).count();
    let mut out = ShortFrames {
        hop_secs: layout.hop_secs(sample_rate),
        ..ShortFrames::default()
    };
    let mut previous = vec![0.0_f32; hz.len()];
    let mut current = vec![0.0_f32; hz.len()];
    let mut rises: Vec<f32> = Vec::with_capacity(mid_bins);
    let mut first = true;
    for_each_frame(mono, layout, |magnitudes| {
        let (mut energy, mut weighted, mut total) = (0.0_f32, 0.0_f32, 0.0_f32);
        let (mut low, mut mid, mut high) = (0.0_f32, 0.0_f32, 0.0_f32);
        rises.clear();
        let bins = magnitudes
            .iter()
            .zip(&hz)
            .zip(&bands)
            .zip(previous.iter().zip(current.iter_mut()));
        for (((magnitude, f), band), (before, now)) in bins {
            energy += magnitude * magnitude;
            weighted += f * magnitude;
            total += magnitude;
            let gain = if *band == Some(FluxBand::Low) {
                LOW_FLUX_LOG_GAIN
            } else {
                FLUX_LOG_GAIN
            };
            *now = (gain * (magnitude - FLUX_MAGNITUDE_FLOOR).max(0.0)).ln_1p();
            let rise = (*now - before).max(0.0);
            match band {
                Some(FluxBand::Low) => low += rise,
                Some(FluxBand::Mid) => {
                    mid += rise;
                    rises.push(rise);
                }
                Some(FluxBand::High) => high += rise,
                None => {}
            }
        }
        // The first frame has nothing to compare with: its whole level
        // would read as flux and dwarf every real onset.
        if first {
            (low, mid, high) = (0.0, 0.0, 0.0);
            rises.clear();
            first = false;
        }
        let peak = rises.iter().copied().fold(0.0_f32, f32::max);
        let rose = rises
            .iter()
            .filter(|rise| peak > 0.0 && **rise > NOISY_RISE_FRACTION * peak)
            .count();
        let breadth = if mid_bins == 0 {
            0.0
        } else {
            rose as f32 / mid_bins as f32
        };
        out.low.push(low);
        out.mid.push(mid);
        out.noisy.push(mid * breadth);
        out.high.push(high);
        out.energy.push(energy);
        out.centroid.push(if total > EPSILON {
            weighted / total
        } else {
            0.0
        });
        std::mem::swap(&mut previous, &mut current);
    })?;
    Ok(out)
}

/// Long pass: chord and lead chroma, band power, mean spectrum.
pub(super) fn long_frames(mono: &[f32], sample_rate: u32) -> Result<LongFrames, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, LONG_FRAME_SECS, LONG_HOP_FRACTION);
    let hz: Vec<f32> = (0..=layout.size / 2)
        .map(|bin| layout.bin_hz(bin, sample_rate))
        .collect();
    let chord_class: Vec<Option<usize>> = hz
        .iter()
        .map(|f| pitch_class_in(*f, CHORD_CHROMA_MIN_HZ, CHORD_CHROMA_MAX_HZ))
        .collect();
    let lead_class: Vec<Option<usize>> = hz
        .iter()
        .map(|f| pitch_class_in(*f, LEAD_CHROMA_MIN_HZ, LEAD_CHROMA_MAX_HZ))
        .collect();
    let band_of: Vec<Option<usize>> = hz
        .iter()
        .map(|f| {
            BAND_EDGES_HZ
                .windows(2)
                .position(|edge| (edge[0]..edge[1]).contains(f))
        })
        .collect();
    let mut out = LongFrames {
        hop_secs: layout.hop_secs(sample_rate),
        mean_power: vec![0.0; hz.len()],
        bin_hz: layout.bin_hz(1, sample_rate),
        ..LongFrames::default()
    };
    let mut count = 0_usize;
    for_each_frame(mono, layout, |magnitudes| {
        let mut chroma = [0.0_f32; PITCH_CLASSES];
        let mut lead = [0.0_f32; PITCH_CLASSES];
        let mut bands = [0.0_f32; BAND_COUNT];
        let bins = magnitudes
            .iter()
            .zip(&chord_class)
            .zip(&lead_class)
            .zip(&band_of)
            .zip(out.mean_power.iter_mut());
        for ((((magnitude, chord), lead_pc), band), mean) in bins {
            let power = magnitude * magnitude;
            *mean += power;
            if let Some(slot) = chord.and_then(|pc| chroma.get_mut(pc)) {
                *slot += magnitude;
            }
            if let Some(slot) = lead_pc.and_then(|pc| lead.get_mut(pc)) {
                *slot += magnitude;
            }
            if let Some(slot) = band.and_then(|b| bands.get_mut(b)) {
                *slot += power;
            }
        }
        out.chroma.push(chroma);
        out.lead.push(lead);
        out.bands.push(bands);
        count += 1;
    })?;
    let frames = count.max(1) as f32;
    out.mean_power.iter_mut().for_each(|power| *power /= frames);
    Ok(out)
}

fn pitch_class_in(hz: f32, low: f32, high: f32) -> Option<usize> {
    if !(low..high).contains(&hz) {
        return None;
    }
    let midi = A4_MIDI + SEMITONES * (hz / A4_HZ).log2();
    Some((midi.round() as i64).rem_euclid(PITCH_CLASSES as i64) as usize)
}
