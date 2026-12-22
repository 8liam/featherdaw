//! Drum loops to kick, snare and hat hits, by spectral band.

use super::config::{
    HAT_LAYER_LEVEL, HIT_MERGE_SECS, HIT_MIN_ADDED, HIT_MIN_WINDOW_SECS, HIT_WINDOW_SECS,
    KICK_SWEEP_LOW_BODY_RATIO, KICK_SWEEP_LOW_RATIO,
};
use super::level::{check, velocity};
use super::types::{DrumHit, DrumOptions, DrumPart};
use crate::config::{
    BODY_BAND_HZ, EPSILON, HAT_MAX_LOW_BODY_RATIO, HAT_MIN_HIGH_RATIO, HIGH_BAND_HZ,
    KICK_MIN_LOW_RATIO, LOW_BAND_HZ, ONSET_FRAME_SECS, ONSET_HOP_FRACTION,
};
use crate::error::AnalysisError;
use crate::features::{FrameLayout, for_each_frame};
use crate::slices::{OnsetSlicing, transient_frames};

/// Energy a hit adds in each band.
#[derive(Debug, Clone, Copy, Default)]
struct Bands {
    /// Under 150 Hz.
    low: f32,
    /// 150 to 500 Hz.
    body: f32,
    /// 500 Hz to 5 kHz.
    middle: f32,
    /// Over 5 kHz.
    high: f32,
}

impl Bands {
    fn total(self) -> f32 {
        self.low + self.body + self.middle + self.high
    }

    fn part(self) -> DrumPart {
        let total = self.total().max(EPSILON);
        let (low, body, high) = (self.low / total, self.body / total, self.high / total);
        let sweep = low >= KICK_SWEEP_LOW_RATIO && low + body >= KICK_SWEEP_LOW_BODY_RATIO;
        if low >= KICK_MIN_LOW_RATIO || sweep {
            DrumPart::Kick
        } else if high >= HAT_MIN_HIGH_RATIO && low + body <= HAT_MAX_LOW_BODY_RATIO {
            DrumPart::Hat
        } else {
            DrumPart::Snare
        }
    }
}

/// The hits of a drum loop, in order of start.
///
/// Method: each transient is measured over the 90 ms after it, or up to the
/// next one, less what was already sounding before it. Mostly low energy is
/// a kick, nearly only high energy a hat, and anything else a snare. A kick
/// with about as much high energy as the loop's own hats gets a hat too.
/// Toms read as kicks or snares, and a hat under a snare is not heard.
pub fn drum_hits(
    samples: &[f32],
    sample_rate: u32,
    options: DrumOptions,
) -> Result<Vec<DrumHit>, AnalysisError> {
    check(samples, sample_rate)?;
    if samples.iter().all(|sample| *sample == 0.0) {
        return Ok(Vec::new());
    }
    let frames = |seconds: f64| (seconds * f64::from(sample_rate)).round() as usize;
    let (longest, shortest) = (frames(HIT_WINDOW_SECS), frames(HIT_MIN_WINDOW_SECS));
    let slicing = OnsetSlicing {
        sensitivity: options.sensitivity,
        ..OnsetSlicing::default()
    };
    let starts = hit_starts(samples, sample_rate, slicing)?;
    let mut hits: Vec<(usize, DrumPart, f32)> = Vec::with_capacity(starts.len());
    let mut kicks: Vec<(usize, f32)> = Vec::new();
    let mut hats: Vec<f32> = Vec::new();
    for (index, start) in starts.iter().copied().enumerate() {
        let next = starts.get(index + 1).copied().unwrap_or(samples.len());
        let window = (next - start).clamp(shortest, longest.max(shortest));
        let after = bands(samples, start, start + window, sample_rate)?;
        // Only the tail of the hit before, not its attack.
        let gap = (start - index.checked_sub(1).map_or(0, |last| starts[last])) / 2;
        let before = bands(samples, start - window.min(gap), start, sample_rate)?;
        // What was ringing already is no louder during the hit.
        let mut added = Bands {
            low: (after.low - before.low).max(0.0),
            body: (after.body - before.body).max(0.0),
            middle: (after.middle - before.middle).max(0.0),
            high: (after.high - before.high).max(0.0),
        };
        if added.total() < after.total() * HIT_MIN_ADDED {
            added = after;
        }
        if added.total() <= EPSILON {
            continue;
        }
        let part = added.part();
        match part {
            DrumPart::Kick => kicks.push((start, added.high)),
            DrumPart::Hat => hats.push(added.high),
            DrumPart::Snare => {}
        }
        hits.push((start, part, added.total()));
    }
    hats.sort_by(f32::total_cmp);
    if let Some(usual) = hats.get(hats.len() / 2) {
        let layered = kicks
            .iter()
            .filter(|(_, high)| *high >= usual * HAT_LAYER_LEVEL)
            .map(|(start, high)| (*start, DrumPart::Hat, *high));
        hits.extend(layered);
        hits.sort_by_key(|(start, ..)| *start);
    }
    let loudest = DrumPart::ALL.map(|part| {
        hits.iter()
            .filter(|(_, other, _)| *other == part)
            .map(|(_, _, energy)| energy.sqrt())
            .fold(0.0, f32::max)
    });
    Ok(hits
        .into_iter()
        .map(|(start, part, energy)| DrumHit {
            start,
            part,
            velocity: velocity(energy.sqrt(), loudest[part as usize]),
        })
        .collect())
}

/// Transients of the whole loop, and those of its low end that no other one
/// is near: a kick changes few frequencies, so under brighter drums it
/// hardly shows in the whole.
fn hit_starts(
    samples: &[f32],
    sample_rate: u32,
    slicing: OnsetSlicing,
) -> Result<Vec<usize>, AnalysisError> {
    let mut starts = transient_frames(samples, sample_rate, slicing)?;
    let reach = (HIT_MERGE_SECS * f64::from(sample_rate)) as usize;
    let mut low = transient_frames(&low_passed(samples, sample_rate), sample_rate, slicing)?;
    low.retain(|at| starts.iter().all(|start| start.abs_diff(*at) > reach));
    starts.extend(low);
    starts.sort_unstable();
    Ok(starts)
}

/// `samples` through two one-pole low-passes at the top of the low band.
fn low_passed(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    let share = 1.0 - (-std::f32::consts::TAU * LOW_BAND_HZ / sample_rate as f32).exp();
    let (mut first, mut second) = (0.0, 0.0);
    samples
        .iter()
        .map(|sample| {
            first += share * (sample - first);
            second += share * (first - second);
            second
        })
        .collect()
}

/// Mean energy per frame in each band of `samples[from..to]`.
fn bands(
    samples: &[f32],
    from: usize,
    to: usize,
    sample_rate: u32,
) -> Result<Bands, AnalysisError> {
    let part = &samples[from..to.min(samples.len())];
    if part.is_empty() {
        return Ok(Bands::default());
    }
    let layout = FrameLayout::for_duration(sample_rate, ONSET_FRAME_SECS, ONSET_HOP_FRACTION);
    let mut bands = Bands::default();
    let mut frames = 0;
    for_each_frame(part, layout, |magnitudes| {
        frames += 1;
        for (bin, magnitude) in magnitudes.iter().enumerate() {
            let hz = layout.bin_hz(bin, sample_rate);
            let band = if hz < LOW_BAND_HZ {
                &mut bands.low
            } else if hz < BODY_BAND_HZ {
                &mut bands.body
            } else if hz < HIGH_BAND_HZ {
                &mut bands.middle
            } else {
                &mut bands.high
            };
            *band += magnitude * magnitude;
        }
    })?;
    let mean = 1.0 / frames as f32;
    Ok(Bands {
        low: bands.low * mean,
        body: bands.body * mean,
        middle: bands.middle * mean,
        high: bands.high * mean,
    })
}
