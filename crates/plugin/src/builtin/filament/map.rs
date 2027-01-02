//! A partial map: how the pitch and level of every partial of a sound move
//! over time, with its spectral envelope and its noise. The generated
//! sources, analyzed files and pictures all become one.

use std::cmp::Ordering;

use super::config::*;

/// Points of the band grid the envelope and noise are kept on.
pub(super) const GRID: usize = 73;
/// Lowest point of the grid, as log2 hertz (45 Hz), and points per octave.
const GRID_LOW: f32 = 5.5;
const GRID_PER_OCTAVE: f32 = 8.0;
/// Level of silence on the envelope, as log2 amplitude (-120 dB).
const ENVELOPE_FLOOR: f32 = -20.0;
/// Half-width, in octaves, of the least stretch one envelope point covers.
const ENVELOPE_REACH: f32 = 0.09;

/// The place of a log2 frequency on the grid, held inside it.
#[inline]
pub(super) fn grid_position(log_hz: f32) -> f32 {
    ((log_hz - GRID_LOW) * GRID_PER_OCTAVE).clamp(0.0, (GRID - 1) as f32)
}

/// The log2 frequency of grid point `index`.
#[inline]
pub(super) fn grid_log_hz(index: usize) -> f32 {
    GRID_LOW + index as f32 / GRID_PER_OCTAVE
}

/// The value of `points` between its grid points.
#[inline]
pub(super) fn read_grid(points: &[f32; GRID], position: f32) -> f32 {
    let index = (position as usize).min(GRID - 2);
    points[index] + (points[index + 1] - points[index]) * (position - index as f32)
}

/// One moment of a sound.
#[derive(Clone)]
pub(super) struct Moment {
    /// Octaves from the map's root, one per slot.
    pub pitch: Vec<f32>,
    /// Amplitude of each slot.
    pub amp: Vec<f32>,
    /// Octaves the melody sits from the root.
    pub drift: f32,
    /// Noise amplitude per root hertz at each grid point.
    pub noise: [f32; GRID],
}

/// A whole sound as partials.
pub(super) struct PartialMap {
    /// Partials that can sound at once. Every row below is this long.
    pub slots: usize,
    pub frames: usize,
    pub seconds: f64,
    /// Log2 hertz the sound plays at on its own key.
    pub root: f32,
    pitch: Vec<f32>,
    amp: Vec<f32>,
    drift: Vec<f32>,
    envelope: Vec<[f32; GRID]>,
    noise: Vec<[f32; GRID]>,
    /// Some moment has noise.
    pub noisy: bool,
}

/// A map read between two of its frames.
pub(super) struct Reading {
    pub drift: f32,
    pub envelope: [f32; GRID],
    pub noise: [f32; GRID],
}

impl PartialMap {
    /// A map of `moments` spread evenly over `seconds`. Allocates.
    pub(super) fn new(root_hz: f64, seconds: f64, moments: &[Moment]) -> Self {
        let slots = moments
            .iter()
            .map(|moment| moment.pitch.len().min(moment.amp.len()))
            .min()
            .unwrap_or(0)
            .min(MAX_PARTIALS);
        let root = root_hz.log2() as f32;
        let mut map = Self {
            slots,
            frames: moments.len(),
            seconds,
            root,
            pitch: Vec::with_capacity(slots * moments.len()),
            amp: Vec::with_capacity(slots * moments.len()),
            drift: Vec::with_capacity(moments.len()),
            envelope: Vec::with_capacity(moments.len()),
            noise: Vec::with_capacity(moments.len()),
            noisy: moments
                .iter()
                .any(|moment| moment.noise.iter().any(|&level| level > 0.0)),
        };
        for moment in moments {
            map.pitch.extend_from_slice(&moment.pitch[..slots]);
            map.amp.extend_from_slice(&moment.amp[..slots]);
            map.drift.push(moment.drift);
            map.envelope.push(envelope(moment, slots, root));
            map.noise.push(moment.noise);
        }
        map
    }

    /// Memory the rows take.
    pub(super) fn bytes(&self) -> usize {
        size_of_val(self.pitch.as_slice())
            + size_of_val(self.amp.as_slice())
            + size_of_val(self.drift.as_slice())
            + size_of_val(self.envelope.as_slice())
            + size_of_val(self.noise.as_slice())
    }

    /// Reads the map at `position`, 0 to 1 across it, writing each slot's
    /// pitch and level.
    pub(super) fn read(&self, position: f32, pitch: &mut [f32], amp: &mut [f32]) -> Reading {
        let last = self.frames.saturating_sub(1);
        let place = position.clamp(0.0, 1.0) * last as f32;
        let first = (place as usize).min(last);
        let second = (first + 1).min(last);
        let mix = place - first as f32;
        let row = |frame: usize| frame * self.slots..(frame + 1) * self.slots;
        blend(
            pitch,
            &self.pitch[row(first)],
            &self.pitch[row(second)],
            mix,
        );
        blend(amp, &self.amp[row(first)], &self.amp[row(second)], mix);
        let mut reading = Reading {
            drift: self.drift[first] + (self.drift[second] - self.drift[first]) * mix,
            envelope: [0.0; GRID],
            noise: [0.0; GRID],
        };
        blend(
            &mut reading.envelope,
            &self.envelope[first],
            &self.envelope[second],
            mix,
        );
        if self.noisy {
            blend(
                &mut reading.noise,
                &self.noise[first],
                &self.noise[second],
                mix,
            );
        }
        reading
    }
}

fn blend(out: &mut [f32], a: &[f32], b: &[f32], mix: f32) {
    for ((out, a), b) in out.iter_mut().zip(a).zip(b) {
        *out = a + (b - a) * mix;
    }
}

/// The spectral envelope of a moment: at each grid point the loudest partial
/// near it, with the gaps between partials bridged, in log2 amplitude.
fn envelope(moment: &Moment, slots: usize, root: f32) -> [f32; GRID] {
    let mut peaks: Vec<(f32, f32)> = moment.pitch[..slots]
        .iter()
        .zip(&moment.amp[..slots])
        .filter(|(_, amp)| **amp > 0.0)
        .map(|(&pitch, &amp)| (pitch + root, amp.log2().max(ENVELOPE_FLOOR)))
        .collect();
    peaks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    if peaks.is_empty() {
        return [ENVELOPE_FLOOR; GRID];
    }
    // Wide enough to see past the valleys between two harmonics.
    let melody = (moment.drift + root).exp2();
    let mut found = [None; GRID];
    for (index, found) in found.iter_mut().enumerate() {
        let centre = grid_log_hz(index);
        let reach = ENVELOPE_REACH.max((1.0 + 0.5 * melody / centre.exp2()).log2().min(0.5));
        let from = peaks.partition_point(|peak| peak.0 < centre - reach);
        *found = peaks[from..]
            .iter()
            .take_while(|peak| peak.0 <= centre + reach)
            .map(|peak| peak.1)
            .reduce(f32::max);
    }
    let known: Vec<(usize, f32)> = found
        .iter()
        .enumerate()
        .filter_map(|(index, level)| level.map(|level| (index, level)))
        .collect();
    std::array::from_fn(|index| {
        let next = known.partition_point(|point| point.0 < index);
        match (
            next.checked_sub(1).and_then(|at| known.get(at)),
            known.get(next),
        ) {
            (Some(a), Some(b)) => {
                let mix = (index - a.0) as f32 / (b.0 - a.0) as f32;
                a.1 + (b.1 - a.1) * mix
            }
            (Some(end), None) | (None, Some(end)) => end.1,
            (None, None) => peaks[0].1,
        }
    })
}
