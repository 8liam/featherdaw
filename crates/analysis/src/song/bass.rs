//! Bass pitch per beat.

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use super::config::{
    BASS_BUSY_FLOOR, BASS_BUSY_RATIO, BASS_FFT_SECS, BASS_FUNDAMENTAL_SHARE, BASS_HARMONIC_WEIGHTS,
    BASS_MAX_HZ, BASS_MAX_MIDI, BASS_MIN_HZ, BASS_MIN_LEVEL, BASS_MIN_MIDI, BASS_RANGE_DB,
    BASS_SKIP_BEATS, BEAT_CUE_TOLERANCE, PEAK_QUANTILE,
};
use super::frames::ShortFrames;
use super::grid::beat_end;
use super::stats::{mean, quantile, unit, window_peak};
use super::types::BassLine;
use crate::config::{A4_HZ, A4_MIDI, EPSILON, SEMITONES};
use crate::error::AnalysisError;

/// Sixteenth steps per beat in 4/4.
const STEPS_PER_BEAT: usize = 4;

/// Bass note per beat from one FFT over the later part of each beat.
///
/// Method: skip the first `BASS_SKIP_BEATS` of the beat so a kick's thump
/// has decayed, take a Hann-windowed FFT of the rest (zero padded to about
/// `BASS_FFT_SECS`), then score every MIDI note in
/// `BASS_MIN_MIDI..=BASS_MAX_MIDI` by its first four harmonics. A note must
/// have its own fundamental at `BASS_FUNDAMENTAL_SHARE` of the strongest low
/// peak, so a chord tone above the range never reads as a bass note an
/// octave down. Beats whose strongest low peak sits `BASS_RANGE_DB` under
/// the song's loudest bass beat read as silent.
///
/// Busyness counts noted beats with a low-band onset on an off-beat
/// sixteenth at least `BASS_BUSY_RATIO` of the on-beat one.
pub(super) fn bass_line(
    mono: &[f32],
    sample_rate: u32,
    beats: &[f64],
    period: f64,
    short: &ShortFrames,
) -> Result<BassLine, AnalysisError> {
    let rate = f64::from(sample_rate);
    let size = ((BASS_FFT_SECS * rate).ceil().max(2.0) as usize).next_power_of_two();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let mut input = fft.make_input_vec();
    let mut output: Vec<Complex<f32>> = fft.make_output_vec();
    let bin_hz = rate as f32 / size as f32;
    let top_bin = (BASS_MAX_HZ * (BASS_HARMONIC_WEIGHTS.len() + 1) as f32 / bin_hz).ceil() as usize;
    let mut readings: Vec<Option<(u8, f32, f32)>> = Vec::with_capacity(beats.len());
    for index in 0..beats.len() {
        let start = beats.get(index).copied().unwrap_or(0.0);
        let end = beat_end(beats, index, period);
        let from = ((start + BASS_SKIP_BEATS * (end - start)) * rate)
            .round()
            .max(0.0) as usize;
        let to = ((end * rate).round().max(0.0) as usize)
            .min(mono.len())
            .min(from + size);
        let Some(segment) = mono.get(from..to).filter(|s| s.len() > 1) else {
            readings.push(None);
            continue;
        };
        let length = segment.len();
        let mut window_sum = 0.0_f32;
        for (slot, position) in input.iter_mut().zip(0..) {
            *slot = match segment.get(position) {
                Some(sample) => {
                    let phase = std::f32::consts::TAU * position as f32 / (length - 1) as f32;
                    let weight = 0.5 - 0.5 * phase.cos();
                    window_sum += weight;
                    sample * weight
                }
                None => 0.0,
            };
        }
        fft.process(&mut input, &mut output)
            .map_err(|error| AnalysisError::Fft(error.to_string()))?;
        let scale = 2.0 / window_sum.max(EPSILON);
        let magnitudes: Vec<f32> = output
            .iter()
            .take(top_bin + 2)
            .map(|bin| bin.norm() * scale)
            .collect();
        readings.push(pick_note(&magnitudes, bin_hz));
    }
    let loudest = readings
        .iter()
        .flatten()
        .map(|r| r.2)
        .fold(0.0_f32, f32::max);
    let floor = loudest * 10_f32.powf(BASS_RANGE_DB / 20.0);
    let notes: Vec<Option<u8>> = readings
        .iter()
        .map(|reading| {
            reading
                .filter(|(_, _, level)| *level >= floor && *level >= BASS_MIN_LEVEL)
                .map(|(note, ..)| note)
        })
        .collect();
    let clarity: Vec<f32> = readings
        .iter()
        .zip(&notes)
        .filter(|(_, note)| note.is_some())
        .filter_map(|(reading, _)| reading.map(|r| r.1))
        .collect();
    let busy = busy_beats(short, beats, period, &notes);
    let noted = notes.iter().flatten().count();
    Ok(BassLine {
        busyness: if noted == 0 {
            0.0
        } else {
            busy as f32 / noted as f32
        },
        confidence: unit(mean(&clarity) * noted as f32 / beats.len().max(1) as f32),
        notes,
    })
}

/// Best note with its clarity (fundamental over the strongest low peak) and
/// the strongest low peak itself.
fn pick_note(magnitudes: &[f32], bin_hz: f32) -> Option<(u8, f32, f32)> {
    let low_bin = (BASS_MIN_HZ / bin_hz).floor() as usize;
    let high_bin = (BASS_MAX_HZ / bin_hz).ceil() as usize;
    let strongest = magnitudes
        .get(low_bin..=high_bin.min(magnitudes.len().saturating_sub(1)))?
        .iter()
        .copied()
        .fold(0.0_f32, f32::max);
    if strongest <= EPSILON {
        return None;
    }
    let at = |hz: f32| {
        let position = hz / bin_hz;
        let below = position.floor() as usize;
        let fraction = position - position.floor();
        let value = |i: usize| magnitudes.get(i).copied().unwrap_or(0.0);
        value(below) * (1.0 - fraction) + value(below + 1) * fraction
    };
    let mut best: Option<(u8, f32, f32)> = None;
    for note in BASS_MIN_MIDI..=BASS_MAX_MIDI {
        let f0 = A4_HZ * 2_f32.powf((f32::from(note) - A4_MIDI) / SEMITONES);
        let fundamental = at(f0);
        if fundamental < BASS_FUNDAMENTAL_SHARE * strongest {
            continue;
        }
        let salience: f32 = BASS_HARMONIC_WEIGHTS
            .iter()
            .enumerate()
            .map(|(h, weight)| weight * at(f0 * (h + 1) as f32))
            .sum();
        if best.is_none_or(|(_, s, _)| salience > s) {
            best = Some((note, salience, fundamental));
        }
    }
    best.map(|(note, _, fundamental)| (note, unit(fundamental / strongest), strongest))
}

fn busy_beats(short: &ShortFrames, beats: &[f64], period: f64, notes: &[Option<u8>]) -> usize {
    let reference = quantile(&short.low, PEAK_QUANTILE);
    let tolerance = BEAT_CUE_TOLERANCE * period / STEPS_PER_BEAT as f64;
    let peak = |time: f64| {
        window_peak(
            &short.low,
            short.hop_secs,
            time - tolerance,
            time + tolerance,
        )
        .map_or(0.0, |(_, v)| v)
    };
    beats
        .iter()
        .enumerate()
        .filter(|(index, _)| notes.get(*index).copied().flatten().is_some())
        .filter(|(index, start)| {
            let step = (beat_end(beats, *index, period) - **start) / STEPS_PER_BEAT as f64;
            let on = peak(**start);
            let off = (1..STEPS_PER_BEAT)
                .map(|s| peak(**start + step * s as f64))
                .fold(0.0_f32, f32::max);
            off >= BASS_BUSY_RATIO * on && off >= BASS_BUSY_FLOOR * reference
        })
        .count()
}
