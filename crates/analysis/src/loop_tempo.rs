//! The tempo a loop was recorded at, for fitting it to a song.

use studio_core::SampleBuffer;

use crate::analyze::mono;
use crate::config::{LOOP_BAR_SNAP, SECS_PER_MINUTE, TEMPO_MIN_SECS};
use crate::features::{estimate_tempo, onset_analysis};

/// The tempo `buffer` was recorded at, in BPM, or `None` when it holds no
/// steady beat.
///
/// Method: the onset tempo estimate (see `estimate_tempo`), folded by
/// octaves toward `song_bpm` so a loop is not fitted at half or double
/// speed. When the loop then lasts within `LOOP_BAR_SNAP` of a whole number
/// of `beats_per_bar` bars, the tempo is nudged so it lasts exactly that
/// many bars, which keeps a stretched loop from drifting against the grid.
pub fn loop_tempo(buffer: &SampleBuffer, beats_per_bar: f64, song_bpm: f32) -> Option<f64> {
    mono_tempo(&mono(buffer), buffer.sample_rate, beats_per_bar, song_bpm)
}

/// `loop_tempo` of samples already averaged to mono.
pub(crate) fn mono_tempo(
    samples: &[f32],
    sample_rate: u32,
    beats_per_bar: f64,
    song_bpm: f32,
) -> Option<f64> {
    if sample_rate == 0 || samples.is_empty() || beats_per_bar <= 0.0 {
        return None;
    }
    let secs = samples.len() as f64 / f64::from(sample_rate);
    if secs < TEMPO_MIN_SECS {
        return None;
    }
    let onsets = onset_analysis(samples, sample_rate).ok()?;
    let bpm = f64::from(
        estimate_tempo(&onsets.envelope, onsets.hop_secs)?
            .folded_toward(song_bpm)
            .bpm,
    );
    let bars = (secs * bpm / f64::from(SECS_PER_MINUTE) / beats_per_bar).round();
    if bars < 1.0 {
        return Some(bpm);
    }
    let snapped = bars * beats_per_bar * f64::from(SECS_PER_MINUTE) / secs;
    Some(if (snapped / bpm - 1.0).abs() <= LOOP_BAR_SNAP {
        snapped
    } else {
        bpm
    })
}
