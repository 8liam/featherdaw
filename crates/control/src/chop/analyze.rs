//! Measures a sound and its parts.

use studio_analysis::config::NATIVE_SAMPLE_RATE;
use studio_analysis::slices::{OnsetSlicing, Segment, describe_segments, transient_frames};
use studio_analysis::{Mode, analyze_buffer, mono};
use studio_core::{Project, SampleBuffer};

use super::config::{LEVEL_SCALE, MAX_ONSETS, SECS_SCALE};
use super::cut::cut_buffer;
use super::source::resolve;
use super::types::{AnalyzeAudioSpec, AudioAnalysisView, SegmentView};
use crate::error::{ControlError, Invalid};

/// Tempo, key, loudness, transients and parts of the audio `spec` names.
/// Every value is an estimate. Decodes the file: blocking.
pub fn analyze_audio(
    project: &Project,
    spec: &AnalyzeAudioSpec,
) -> Result<AudioAnalysisView, ControlError> {
    let source = resolve(project, &spec.source)?;
    let buffer = studio_media::decode_file(&source.path, NATIVE_SAMPLE_RATE)?;
    let samples = mono(&buffer);
    let rate = buffer.sample_rate;
    let (first, end) = match source.window {
        Some(window) => window.frames(rate, samples.len()),
        None => (0, samples.len()),
    };
    if end <= first {
        return Err(Invalid::EmptyAudio(source.path).into());
    }
    let cut = cut_buffer(project, &buffer, &samples, source.window, &spec.slicing)?;
    let whole = analyze_buffer(&part(&buffer, first, end))?;
    let seconds = |frame: usize| rounded(frame as f64 / f64::from(rate), SECS_SCALE);
    let onsets = transient_frames(&samples[first..end], rate, OnsetSlicing::default())?;
    let segments = describe_segments(&samples, rate, &cut.spans);
    Ok(AudioAnalysisView {
        path: source.path,
        start: seconds(first),
        end: seconds(end),
        sample_rate: rate,
        bpm: whole.tempo.map(|tempo| level(tempo.bpm)),
        bpm_confidence: whole.tempo.map(|tempo| level(tempo.confidence)),
        key: whole.key.map(|key| {
            let mode = match key.mode {
                Mode::Major => "major",
                Mode::Minor => "minor",
            };
            format!("{} {mode}", key.tonic.name())
        }),
        key_confidence: whole.key.map(|key| level(key.confidence)),
        lufs: whole.loudness_lufs.map(level),
        peak_db: level(whole.peak_dbfs),
        onsets: onsets
            .into_iter()
            .take(MAX_ONSETS)
            .map(|frame| seconds(first + frame))
            .collect(),
        segments: segments
            .iter()
            .map(|segment| segment_view(segment, &seconds))
            .collect(),
    })
}

fn segment_view(segment: &Segment, seconds: &impl Fn(usize) -> f64) -> SegmentView {
    SegmentView {
        start: seconds(segment.span.start as usize),
        end: seconds(segment.span.end as usize),
        db: level(segment.rms_dbfs),
        note: segment.pitch.as_ref().map(|pitch| pitch.midi),
        cents: segment
            .pitch
            .as_ref()
            .map(|pitch| pitch.cents.round() as i32),
    }
}

/// Frames `first..end` of every channel.
fn part(buffer: &SampleBuffer, first: usize, end: usize) -> SampleBuffer {
    let data: Vec<f32> = buffer
        .data
        .chunks_exact(buffer.frames.max(1))
        .flat_map(|plane| &plane[first..end])
        .copied()
        .collect();
    SampleBuffer {
        sample_rate: buffer.sample_rate,
        channels: buffer.channels,
        frames: end - first,
        data: data.into_boxed_slice(),
    }
}

pub(super) fn rounded(value: f64, scale: f64) -> f64 {
    (value * scale).round() / scale
}

fn level(value: f32) -> f64 {
    rounded(f64::from(value), LEVEL_SCALE)
}
