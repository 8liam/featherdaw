//! Entry points: decode a song and run every stage over it.

use std::path::Path;

use super::bass::bass_line;
use super::beats::{beat_cues, downbeat_phase, onset_envelope, track_beats};
use super::config::{BEATS_PER_BAR, LOW_CONFIDENCE, MIN_SECTION_BARS};
use super::drums::analyze_drums;
use super::frames::{Chroma, long_frames, short_frames};
use super::grid::bars_from_beats;
use super::harmony::{
    HALF_BAR_BEATS, beat_chroma, chord_spans, detect_chords, estimate_key, find_progression,
    numeral, total_chroma,
};
use super::mix::{band_levels, band_power, loudness, stereo_width, texture, tilt};
use super::sections::{BarInputs, bar_infos, sections};
use super::types::{BeatGrid, SongAnalysis, TempoInfo};
use crate::config::{NATIVE_SAMPLE_RATE, ONSET_DELTA, PITCH_CLASSES};
use crate::error::AnalysisError;
use crate::features::{duration_secs, pick_peaks};

/// Decodes `path` (wav, flac, mp3, ogg and the rest `studio_media` reads) at
/// its own sample rate and analyzes it. Mono files count as identical
/// channels.
pub fn analyze_song(path: &Path) -> Result<SongAnalysis, AnalysisError> {
    let buffer = studio_media::decode_file(path, NATIVE_SAMPLE_RATE)?;
    let frames = buffer.frames;
    let left = buffer.data.get(..frames).ok_or(AnalysisError::Empty)?;
    let right = if buffer.channels >= 2 {
        buffer.data.get(frames..2 * frames).unwrap_or(left)
    } else {
        left
    };
    analyze_song_samples(left, right, buffer.sample_rate)
}

/// Analyzes a whole mixed song given as two channels. Pass the same slice
/// twice for mono. Channels are cut to the shorter one.
///
/// Stages: two STFT passes; tempo and beats from a band-weighted onset
/// envelope; downbeat phase from back-beat snares and chord changes; bass
/// pitch per beat; chords per half bar, then the key, numerals and the chord
/// loop; drum hits per sixteenth; bar features; sections from bar-feature
/// novelty; whole-mix levels, tilt, width and texture.
pub fn analyze_song_samples(
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
) -> Result<SongAnalysis, AnalysisError> {
    if sample_rate == 0 {
        return Err(AnalysisError::InvalidSampleRate);
    }
    let length = left.len().min(right.len());
    let (left, right) = (
        left.get(..length).unwrap_or(&[]),
        right.get(..length).unwrap_or(&[]),
    );
    if length == 0 {
        return Err(AnalysisError::Empty);
    }
    let mono: Vec<f32> = left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect();
    let duration = duration_secs(&mono, sample_rate);
    let short = short_frames(&mono, sample_rate)?;
    let long = long_frames(&mono, sample_rate)?;
    let mut warnings = Vec::new();

    let envelope = onset_envelope(&short);
    let track = track_beats(&envelope, short.hop_secs);
    let period = track.period_secs();
    let tracked_chroma = beat_chroma(&long.chroma, long.hop_secs, &track.beats, period);
    let cues = beat_cues(&short, &track.beats, &tracked_chroma, period);
    let per_bar = usize::from(BEATS_PER_BAR);
    let (phase, downbeat_confidence) = downbeat_phase(&cues, per_bar);
    let beats: Vec<f64> = track.beats.get(phase..).unwrap_or(&[]).to_vec();
    let bars = bars_from_beats(&beats, per_bar, period);

    let bass = bass_line(&mono, sample_rate, &beats, period, &short)?;
    let chroma = tracked_chroma.get(phase..).unwrap_or(&[]).to_vec();
    let lead = beat_chroma(&long.lead, long.hop_secs, &beats, period);
    let half_chroma: Vec<Chroma> = (0..bars.len() * per_bar / HALF_BAR_BEATS)
        .map(|half| {
            total_chroma(
                chroma
                    .get(half * HALF_BAR_BEATS..(half + 1) * HALF_BAR_BEATS)
                    .unwrap_or(&[]),
            )
        })
        .collect();
    let half_bass: Vec<Option<u8>> = (0..half_chroma.len())
        .map(|half| {
            bass.notes
                .get(half * HALF_BAR_BEATS)
                .copied()
                .flatten()
                .map(|midi| midi % PITCH_CLASSES as u8)
        })
        .collect();
    let halves = detect_chords(&half_chroma, &half_bass);
    let mut chords = chord_spans(&halves);
    let key = estimate_key(&total_chroma(&chroma), &chords, per_bar);
    if let Some(key) = key {
        for span in &mut chords {
            span.numeral = Some(numeral(span.root, span.quality, key));
        }
    }
    let progression = find_progression(&halves, key);

    let drums = analyze_drums(&short, &bars);
    let onsets: Vec<f64> = pick_peaks(&envelope, short.hop_secs, ONSET_DELTA)
        .into_iter()
        .map(|frame| frame as f64 * f64::from(short.hop_secs))
        .collect();
    let inputs = BarInputs {
        left,
        right,
        sample_rate,
        long: &long,
        drums: &drums.activity,
        bass: &bass.notes,
        chords: &halves,
        beat_chroma: &chroma,
        beat_lead: &lead,
        onsets: &onsets,
        beats_per_bar: per_bar,
    };
    let bar_list = bar_infos(&bars, &inputs);
    let bar_chroma: Vec<Chroma> = (0..bars.len())
        .map(|bar| {
            total_chroma(
                chroma
                    .get(bar * per_bar..(bar + 1) * per_bar)
                    .unwrap_or(&[]),
            )
        })
        .collect();
    let section_list = sections(&bar_list, &bars, &bar_chroma, &inputs);

    if track.confidence < LOW_CONFIDENCE {
        warnings.push(format!(
            "tempo is uncertain (confidence {:.2})",
            track.confidence
        ));
    }
    if downbeat_confidence < LOW_CONFIDENCE {
        warnings.push("bar lines may be off by a beat or two".to_owned());
    }
    if key.is_none() {
        warnings.push("no clear key".to_owned());
    }
    if drums.grid.bars_used == 0 {
        warnings.push("no drum pattern found".to_owned());
    }
    if bass.notes.iter().all(Option::is_none) {
        warnings.push("no clear bass line".to_owned());
    }
    if progression.is_none() {
        warnings.push("no repeating chord loop".to_owned());
    }
    if bars.len() < MIN_SECTION_BARS {
        warnings.push("too short for sections".to_owned());
    }

    let whole_bands = band_power(&long, 0..long.bands.len());
    Ok(SongAnalysis {
        duration_secs: duration,
        sample_rate,
        tempo: TempoInfo {
            bpm: track.bpm,
            confidence: track.confidence,
        },
        grid: BeatGrid {
            beats_per_bar: BEATS_PER_BAR,
            first_downbeat_secs: beats.first().copied().unwrap_or(0.0),
            beat_times_secs: beats,
            downbeat_confidence,
        },
        key,
        loudness: loudness(left, right, sample_rate),
        bands: band_levels(&whole_bands),
        tilt_db_per_octave: tilt(&long),
        stereo_width: stereo_width(left, right),
        bars: bar_list,
        sections: section_list,
        chords,
        progression,
        drums: drums.grid,
        bass,
        texture: texture(&short, onsets.len(), duration),
        warnings,
    })
}
