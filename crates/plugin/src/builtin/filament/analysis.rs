//! Turning a recording into partials. Every 1/8 of a window a spectrum is
//! taken; its peaks, placed to a small fraction of a bin by the phase of a
//! second transform through the window's slope, are joined from one spectrum
//! to the next into partials. Short or shaking partials are noise: they and
//! everything between the partials are kept as a noise level per band. A
//! pitch detector gives the melody, which sets the root.

use std::f64::consts::TAU;

use realfft::RealFftPlanner;

use super::config::*;
use super::map::{GRID, Moment, PartialMap, grid_position};
use super::spectrum::{WINDOW, lobe, window};
use crate::builtin::dsp::PitchDetector;

/// A partial at one moment, at a fractional bin.
#[derive(Clone, Copy)]
struct Peak {
    bin: f64,
    amp: f64,
}

/// A partial from birth to death.
struct Track {
    start: usize,
    peaks: Vec<Peak>,
}

impl Track {
    /// How much the frequency shakes, in bins per frame per frame. Vibrato
    /// and slides turn slowly; the peaks of noise do not.
    fn shake(&self) -> f64 {
        let turns = self.peaks.windows(3);
        let count = turns.len().max(1) as f64;
        let sum: f64 = turns
            .map(|peaks| (peaks[0].bin - 2.0 * peaks[1].bin + peaks[2].bin).abs())
            .sum();
        sum / count
    }

    /// Holds the pitch over the window at either end: it hangs over the
    /// partial's edge there, which pulls the reading off.
    fn settle(&mut self) {
        const EDGE: usize = ANALYSIS_OVERLAP;
        let last = self.peaks.len().saturating_sub(1);
        if last < 2 * EDGE {
            return;
        }
        let (first_bin, last_bin) = (self.peaks[EDGE].bin, self.peaks[last - EDGE].bin);
        for index in 0..EDGE {
            self.peaks[index].bin = first_bin;
            self.peaks[last - index].bin = last_bin;
        }
    }

    fn tonal(&self, frames: usize) -> bool {
        self.peaks.len() >= MIN_TRACK.min(frames) && self.shake() < MAX_SHAKE
    }
}

/// The window sizes and scales of one analysis.
struct Setup {
    rate: f64,
    size: usize,
    hop: usize,
    frames: usize,
}

impl Setup {
    fn hz(&self, bin: f64) -> f64 {
        bin * self.rate / self.size as f64
    }
}

/// Analyzes mono `samples` at `rate`, telling `progress` how far it is, 0 to
/// 1. Allocates.
pub(super) fn analyze(rate: f64, samples: &[f64], progress: &dyn Fn(f32)) -> PartialMap {
    let size = ((rate * ANALYSIS_SECONDS) as usize)
        .max(MIN_ANALYSIS)
        .next_power_of_two();
    let hop = size / ANALYSIS_OVERLAP;
    let setup = Setup {
        rate,
        size,
        hop,
        frames: samples.len() / hop + 1,
    };
    let (peaks, powers) = spectra(&setup, samples, &|share| progress(share * SPECTRA_DONE));
    let melody = melody(&setup, samples, &peaks, &|share| {
        progress(SPECTRA_DONE + share * (MELODY_DONE - SPECTRA_DONE));
    });
    let mut tonal = follow(&setup, &peaks);
    tonal.retain(|track| track.tonal(setup.frames));
    tonal.iter_mut().for_each(Track::settle);
    let bands = residual(&setup, &tonal, &powers);
    let seconds = ((setup.frames - 1) * hop) as f64 / rate;
    let moments = moments(&setup, &tonal, &melody, bands);
    PartialMap::new(melody.root, seconds.max(1.0 / rate), &moments)
}

/// The peaks of every spectrum, lowest first, and the power of its bins.
fn spectra(
    setup: &Setup,
    samples: &[f64],
    progress: &dyn Fn(f32),
) -> (Vec<Vec<Peak>>, Vec<Vec<f32>>) {
    let size = setup.size;
    let place = |n: usize| (n as f64 - size as f64 / 2.0) / size as f64;
    let shape: Vec<f64> = (0..size).map(|n| window(place(n))).collect();
    let slope: Vec<f64> = (0..size)
        .map(|n| {
            WINDOW
                .iter()
                .enumerate()
                .map(|(term, weight)| {
                    let turn = TAU * term as f64;
                    -weight * turn / size as f64 * (turn * place(n)).sin()
                })
                .sum()
        })
        .collect();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(size);
    let mut input = fft.make_input_vec();
    let mut scratch = fft.make_scratch_vec();
    let (mut bins, mut slopes) = (fft.make_output_vec(), fft.make_output_vec());
    let mut found = Vec::with_capacity(setup.frames);
    let mut powers = Vec::with_capacity(setup.frames);
    for frame in 0..setup.frames {
        progress(frame as f32 / setup.frames as f32);
        let mut transform = |shape: &[f64], output: &mut Vec<_>| {
            for (n, (value, weight)) in input.iter_mut().zip(shape).enumerate() {
                let sample = (frame * setup.hop + n)
                    .checked_sub(size / 2)
                    .and_then(|at| samples.get(at));
                *value = sample.copied().unwrap_or(0.0) * weight;
            }
            // The buffers come from the plan, so the lengths always match.
            let _ = fft.process_with_scratch(&mut input, output, &mut scratch);
        };
        transform(&shape, &mut bins);
        transform(&slope, &mut slopes);
        let power: Vec<f64> = bins.iter().map(|bin| bin.norm_sqr()).collect();
        let peaks = (1..power.len().saturating_sub(1))
            .filter(|&k| power[k] > power[k - 1] && power[k] >= power[k + 1])
            .filter_map(|k| {
                let turn = (slopes[k] * bins[k].conj()).im / power[k].max(f64::MIN_POSITIVE);
                let offset = -turn * size as f64 / TAU;
                let level = lobe(offset);
                (offset.abs() <= 1.0).then(|| Peak {
                    bin: k as f64 + offset,
                    amp: 2.0 * power[k].sqrt() / (size as f64 * level),
                })
            })
            .collect::<Vec<_>>();
        found.push(peaks);
        powers.push(power.iter().map(|&power| power as f32).collect());
    }
    let loudest = found
        .iter()
        .flatten()
        .map(|peak| peak.amp)
        .fold(0.0, f64::max);
    for peaks in &mut found {
        peaks.retain(|peak| peak.amp > loudest * PEAK_FLOOR);
        if peaks.len() > MAX_PARTIALS {
            peaks.sort_by(|a, b| b.amp.total_cmp(&a.amp));
            peaks.truncate(MAX_PARTIALS);
            peaks.sort_by(|a, b| a.bin.total_cmp(&b.bin));
        }
    }
    (found, powers)
}

/// Joins peaks into partials: the loudest partial picks first, and takes the
/// nearest free peak within reach.
fn follow(setup: &Setup, peaks: &[Vec<Peak>]) -> Vec<Track> {
    let mut done = Vec::new();
    let mut live: Vec<Track> = Vec::new();
    for (frame, peaks) in peaks.iter().enumerate() {
        let mut free = vec![true; peaks.len()];
        live.sort_by(|a, b| {
            let level = |track: &Track| track.peaks.last().map_or(0.0, |peak| peak.amp);
            level(b).total_cmp(&level(a))
        });
        let mut next = Vec::with_capacity(peaks.len());
        for mut track in live {
            let Some(last) = track.peaks.last().copied() else {
                continue;
            };
            let reach = (last.bin * TRACK_REACH).max(TRACK_BINS);
            let from = peaks.partition_point(|peak| peak.bin < last.bin - reach);
            let nearest = peaks[from..]
                .iter()
                .enumerate()
                .take_while(|(_, peak)| peak.bin <= last.bin + reach)
                .filter(|(index, _)| free[from + index])
                .min_by(|(_, a), (_, b)| {
                    let away = |peak: &Peak| (peak.bin - last.bin).abs();
                    away(a).total_cmp(&away(b))
                });
            if let Some((index, peak)) = nearest {
                free[from + index] = false;
                track.peaks.push(*peak);
                next.push(track);
            } else {
                done.push(track);
            }
        }
        next.extend(
            peaks
                .iter()
                .zip(&free)
                .filter(|(_, free)| **free)
                .map(|(peak, _)| Track {
                    start: frame,
                    peaks: vec![*peak],
                }),
        );
        live = next;
    }
    done.extend(live);
    debug_assert!(done.iter().all(|track| track.start < setup.frames));
    done
}

/// The pitch over time: octaves from the root at each frame.
struct Melody {
    root: f64,
    drift: Vec<f64>,
}

fn melody(setup: &Setup, samples: &[f64], peaks: &[Vec<Peak>], progress: &dyn Fn(f32)) -> Melody {
    let mut detector = PitchDetector::default();
    detector.allocate(setup.rate, setup.hop);
    let mut pitches: Vec<Option<f64>> = vec![None; setup.frames];
    let lag = detector.span() / 2;
    let padding = std::iter::repeat_n(&0.0, lag + setup.hop);
    for (index, sample) in samples.iter().chain(padding).enumerate() {
        if !detector.push(*sample as f32) {
            continue;
        }
        progress((index as f32 / samples.len().max(1) as f32).min(1.0));
        // A detection describes the middle of the input it read.
        let frame = (index + 1)
            .checked_sub(lag)
            .map(|centre| centre / setup.hop);
        if let (Some(frame), Some(pitch)) = (frame, detector.latest())
            && let Some(slot) = pitches.get_mut(frame)
        {
            *slot = peaks
                .get(frame)
                .and_then(|peaks| refine(setup, peaks, pitch.frequency));
        }
    }
    let mut known: Vec<f64> = pitches.iter().flatten().map(|hz| hz.log2()).collect();
    if (known.len() as f64) < PITCHED_SHARE * setup.frames as f64 || known.is_empty() {
        return Melody {
            root: UNPITCHED_ROOT,
            drift: vec![0.0; setup.frames],
        };
    }
    known.sort_by(f64::total_cmp);
    let root = known[known.len() / 2];
    // Frames without a pitch slide between the ones around them.
    let voiced: Vec<(usize, f64)> = pitches
        .iter()
        .enumerate()
        .filter_map(|(frame, hz)| hz.map(|hz| (frame, hz.log2() - root)))
        .collect();
    let drift = (0..setup.frames)
        .map(|frame| {
            let next = voiced.partition_point(|point| point.0 < frame);
            let before = next.checked_sub(1).and_then(|at| voiced.get(at));
            match (before, voiced.get(next)) {
                (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (frame - a.0) as f64 / (b.0 - a.0) as f64,
                (Some(end), None) | (None, Some(end)) => end.1,
                (None, None) => 0.0,
            }
        })
        .collect();
    Melody {
        root: root.exp2(),
        drift,
    }
}

fn common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

/// Settles a rough pitch with the partials: moves it up when they all sit on
/// multiples of a higher one, then to where they agree it is.
fn refine(setup: &Setup, peaks: &[Peak], rough: f64) -> Option<f64> {
    let loudest = peaks.iter().map(|peak| peak.amp).fold(0.0, f64::max);
    let votes = |pitch: f64| {
        peaks
            .iter()
            .filter(move |peak| peak.amp > VOTE_FLOOR * loudest)
            .filter_map(move |peak| {
                let hz = setup.hz(peak.bin);
                let number = (hz / pitch).round();
                let close = (hz / (number * pitch) - 1.0).abs() < VOTE_REACH;
                (number >= 1.0 && close).then_some((number, hz, peak.amp))
            })
    };
    let shared = votes(rough).fold(0, |shared, (number, ..)| {
        common_divisor(shared, number as u32)
    });
    let pitch = rough * f64::from(shared.max(1));
    let (sum, weight) = votes(pitch)
        .filter(|(number, ..)| *number <= VOTE_HARMONICS)
        .fold((0.0, 0.0), |(sum, weight), (number, hz, amp)| {
            let power = amp * amp;
            (sum + power * hz / number, weight + power)
        });
    (weight > 0.0).then(|| sum / weight)
}

/// The noise of each frame: what the partials do not cover, as an amplitude
/// per root hertz on the band grid.
fn residual(setup: &Setup, tonal: &[Track], powers: &[Vec<f32>]) -> Vec<[f32; GRID]> {
    let bins = setup.size / 2 + 1;
    let energy: f64 = (0..setup.size)
        .map(|n| window(n as f64 / setup.size as f64 - 0.5).powi(2))
        .sum();
    let scale = 2.0 / (setup.rate * energy);
    let places: Vec<usize> = (0..bins)
        .map(|bin| {
            let hz = setup.hz(bin as f64).max(1.0);
            grid_position(hz.log2() as f32).round() as usize
        })
        .collect();
    let mut covered = vec![vec![]; powers.len()];
    for track in tonal {
        for (offset, peak) in track.peaks.iter().enumerate() {
            covered[track.start + offset].push(peak.bin.round() as usize);
        }
    }
    let mut free = vec![true; bins];
    powers
        .iter()
        .zip(&covered)
        .map(|(power, peaks)| {
            free.fill(true);
            for &peak in peaks {
                let range = peak.saturating_sub(PEAK_REACH)..(peak + PEAK_REACH + 1).min(bins);
                free[range].fill(false);
            }
            let mut sums = [(0.0_f64, 0_u32); GRID];
            for ((&power, &place), &free) in power.iter().zip(&places).zip(&free) {
                if free {
                    sums[place].0 += f64::from(power);
                    sums[place].1 += 1;
                }
            }
            let density: [Option<f32>; GRID] = sums.map(|(sum, count)| {
                (count > 0).then(|| (sum / f64::from(count) * scale).sqrt() as f32)
            });
            bridge(&density)
        })
        .collect()
}

/// Fills the bands no bin fell into from their neighbours; low bands are
/// narrower than a bin.
fn bridge(density: &[Option<f32>; GRID]) -> [f32; GRID] {
    let nearest = |index: usize| {
        (0..GRID)
            .filter_map(|other| density[other].map(|level| (other.abs_diff(index), level)))
            .min_by_key(|(away, _)| *away)
    };
    std::array::from_fn(|index| match (density[index], nearest(index)) {
        (Some(level), _) => level,
        // A wide gap is all partials, so there is no noise to hear in it.
        (None, Some((away, level))) => level / away as f32,
        (None, None) => 0.0,
    })
}

/// Lays the partials out in slots. A slot is free again two frames after its
/// partial ends, so a silent frame always lies between two partials.
fn moments(
    setup: &Setup,
    tonal: &[Track],
    melody: &Melody,
    bands: Vec<[f32; GRID]>,
) -> Vec<Moment> {
    let mut order: Vec<&Track> = tonal.iter().collect();
    order.sort_by_key(|track| track.start);
    let mut ends: Vec<usize> = Vec::new();
    let mut placed = Vec::with_capacity(order.len());
    for track in order {
        let end = track.start + track.peaks.len() + 2;
        let slot = match ends.iter().position(|&free| free <= track.start) {
            Some(slot) => {
                ends[slot] = end;
                slot
            }
            None if ends.len() < MAX_PARTIALS => {
                ends.push(end);
                ends.len() - 1
            }
            None => continue,
        };
        placed.push((slot, track));
    }
    let slots = ends.len().max(1);
    let mut moments: Vec<Moment> = bands
        .into_iter()
        .zip(&melody.drift)
        .map(|(noise, &drift)| Moment {
            pitch: vec![0.0; slots],
            amp: vec![0.0; slots],
            drift: drift as f32,
            noise,
        })
        .collect();
    let root = melody.root.log2();
    for (slot, track) in placed {
        let pitch = |peak: &Peak| (setup.hz(peak.bin).max(1.0).log2() - root) as f32;
        for (offset, peak) in track.peaks.iter().enumerate() {
            let moment = &mut moments[track.start + offset];
            moment.pitch[slot] = pitch(peak);
            moment.amp[slot] = peak.amp as f32;
        }
        // The silent frames either side share the pitch, so it fades in and
        // out in place.
        let before = track.start.checked_sub(1);
        let after = Some(track.start + track.peaks.len());
        for (frame, peak) in [(before, track.peaks.first()), (after, track.peaks.last())] {
            if let (Some(moment), Some(peak)) = (frame.and_then(|at| moments.get_mut(at)), peak) {
                moment.pitch[slot] = pitch(peak);
            }
        }
    }
    moments
}
