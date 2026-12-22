//! Cuts a decoded file the way a slicing request asks.

use std::path::Path;

use studio_analysis::config::NATIVE_SAMPLE_RATE;
use studio_analysis::mono;
use studio_analysis::slices::{BeatTempo, OnsetSlicing, SliceMode, SliceSpan, slice_points};
use studio_core::{PPQ, Project, SampleBuffer, ticks_per_bar};
use studio_plugin::builtin::MAX_SLICES;

use super::source::Window;
use crate::apply::{slice_setting, slicing::*, tempo};
use crate::command::SliceSpec;
use crate::error::{ControlError, Invalid};

/// A file and where it is cut. Spans are in frames from the file's start.
pub(crate) struct Cut {
    pub sample_rate: u32,
    /// Length of the file.
    pub frames: u64,
    /// At least one, by start.
    pub spans: Vec<SliceSpan>,
    /// Tempo of a beat grid.
    pub bpm: Option<f64>,
}

/// Decodes `path` and cuts all of it.
pub(crate) fn cut_file(
    project: &Project,
    path: &Path,
    slicing: &SliceSpec,
) -> Result<Cut, ControlError> {
    let buffer = studio_media::decode_file(path, NATIVE_SAMPLE_RATE)?;
    cut_buffer(project, &buffer, &mono(&buffer), None, slicing)
}

/// Cuts the `window` of a decoded file, whose channels average to `samples`.
/// Ranges and markers are times in the file, so they ignore the window.
pub(super) fn cut_buffer(
    project: &Project,
    buffer: &SampleBuffer,
    samples: &[f32],
    window: Option<Window>,
    slicing: &SliceSpec,
) -> Result<Cut, ControlError> {
    let rate = buffer.sample_rate;
    let frames = buffer.frames as u64;
    let mut bpm = None;
    let spans = match slicing {
        SliceSpec::Ranges { ranges_secs } => range_spans(ranges_secs, rate, frames)?,
        SliceSpec::Markers { starts_secs } => {
            let mut starts = marker_frames(starts_secs, rate, frames)?;
            starts.sort_unstable();
            starts.dedup();
            let ends = starts.iter().copied().skip(1).chain([frames]);
            starts
                .iter()
                .zip(ends)
                .map(|(start, end)| SliceSpan { start: *start, end })
                .collect()
        }
        slicing => {
            let (first, end) = match window {
                Some(window) => window.frames(rate, samples.len()),
                None => (0, samples.len()),
            };
            let points = slice_points(&samples[first..end], rate, mode(project, slicing)?)?;
            bpm = points.bpm;
            let shift = first as u64;
            points
                .spans()
                .into_iter()
                .map(|span| SliceSpan {
                    start: span.start + shift,
                    end: span.end + shift,
                })
                .collect()
        }
    };
    Ok(Cut {
        sample_rate: rate,
        frames,
        spans,
        bpm,
    })
}

/// How the analysis cuts for `slicing`. Markers and ranges need none, so
/// they ask for the cheapest cut.
fn mode(project: &Project, slicing: &SliceSpec) -> Result<SliceMode, Invalid> {
    Ok(match *slicing {
        SliceSpec::Onsets {
            sensitivity,
            min_length_ms,
        } => SliceMode::Onsets(detection(sensitivity, min_length_ms)?),
        SliceSpec::Syllables {
            sensitivity,
            min_length_ms,
        } => SliceMode::Syllables(detection(sensitivity, min_length_ms)?),
        SliceSpec::Grid { slices } if (1..=MAX_SLICES as u32).contains(&slices) => {
            SliceMode::Grid { slices }
        }
        SliceSpec::Grid { slices } => return Err(Invalid::SliceCount(slices)),
        SliceSpec::Beats { beats, bpm } => SliceMode::Beats {
            beats: slice_setting(BEATS, beats, BEATS_RANGE)?,
            tempo: match bpm {
                Some(bpm) => BeatTempo::Fixed(tempo(bpm)?),
                None => BeatTempo::Detect {
                    song_bpm: project.tempo.0,
                    beats_per_bar: ticks_per_bar(project.time_signature).0 as f64 / f64::from(PPQ),
                },
            },
        },
        SliceSpec::Markers { .. } | SliceSpec::Ranges { .. } => SliceMode::Grid { slices: 1 },
    })
}

fn detection(
    sensitivity: Option<f32>,
    min_length_ms: Option<f64>,
) -> Result<OnsetSlicing, Invalid> {
    let default = OnsetSlicing::default();
    let sensitivity = sensitivity.unwrap_or(default.sensitivity);
    slice_setting(SENSITIVITY, f64::from(sensitivity), SENSITIVITY_RANGE)?;
    let min_length_secs = match min_length_ms {
        Some(ms) => slice_setting(MIN_LENGTH, ms, MIN_LENGTH_RANGE)? / MS_PER_SEC,
        None => default.min_length_secs,
    };
    Ok(OnsetSlicing {
        sensitivity,
        min_length_secs,
    })
}

fn count(slices: usize) -> Result<(), Invalid> {
    if (1..=MAX_SLICES).contains(&slices) {
        return Ok(());
    }
    Err(Invalid::SliceCount(
        u32::try_from(slices).unwrap_or(u32::MAX),
    ))
}

/// Marker times as frames of a file `frames` long.
pub(crate) fn marker_frames(
    secs: &[f64],
    sample_rate: u32,
    frames: u64,
) -> Result<Vec<u64>, Invalid> {
    count(secs.len())?;
    let rate = f64::from(sample_rate);
    let length = frames as f64;
    secs.iter()
        .map(|start| {
            let frame = (start * rate).round();
            if (0.0..length).contains(&frame) {
                Ok(frame as u64)
            } else {
                Err(Invalid::SliceMarker(*start, length / rate))
            }
        })
        .collect()
}

/// Ranges as spans by start. Each needs a start of its own, since slices are
/// known by it.
fn range_spans(
    ranges: &[(f64, f64)],
    sample_rate: u32,
    frames: u64,
) -> Result<Vec<SliceSpan>, Invalid> {
    let starts: Vec<f64> = ranges.iter().map(|(start, _)| *start).collect();
    let starts = marker_frames(&starts, sample_rate, frames)?;
    let rate = f64::from(sample_rate);
    let mut spans = Vec::with_capacity(ranges.len());
    for ((start_secs, end_secs), start) in ranges.iter().zip(starts) {
        // An end a hair past the file, from rounding, is the file's end.
        let end = ((end_secs * rate).round().max(0.0) as u64).min(frames);
        if end <= start || !end_secs.is_finite() {
            return Err(Invalid::SliceRange(*start_secs, *end_secs));
        }
        spans.push(SliceSpan { start, end });
    }
    spans.sort_unstable_by_key(|span| span.start);
    if let Some(pair) = spans.windows(2).find(|pair| pair[0].start == pair[1].start) {
        return Err(Invalid::SliceStartTwice(pair[0].start as f64 / rate));
    }
    Ok(spans)
}
