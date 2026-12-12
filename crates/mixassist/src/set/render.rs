//! Rendering a set and checking it for clipping and silent gaps.

use std::sync::Arc;

use studio_core::Project;
use studio_plugin::Registry;

use super::ticks_to_secs;
use crate::config::{CLIP_LEVEL, DEFAULT_RENDER_SAMPLE_RATE, GAP_WINDOW_SECS, SILENCE_DBFS};
use crate::error::MixError;
use crate::measure::{render, to_db};
use crate::types::{GapView, SetRenderRequest, SetRenderResponse};

/// Renders the project to a WAV file and lists silent stretches between
/// the start and the end of the last clip. Blocking.
pub fn set_render(
    project: &Project,
    registry: Arc<Registry>,
    request: &SetRenderRequest,
) -> Result<SetRenderResponse, MixError> {
    let sample_rate = request.sample_rate.unwrap_or(DEFAULT_RENDER_SAMPLE_RATE);
    let rendered = render(project, &registry, request.path.clone(), sample_rate)?;
    let song_secs = song_end_secs(project);
    let silent_gaps = silent_gaps(&rendered.channels, sample_rate, song_secs);
    Ok(SetRenderResponse {
        path: request.path.clone(),
        seconds: rendered.seconds,
        peak_dbfs: to_db(rendered.peak),
        clipping: rendered.peak > CLIP_LEVEL,
        silent_gaps,
    })
}

/// End of the last clip in seconds, at the project tempo.
fn song_end_secs(project: &Project) -> f64 {
    let end = project
        .playlist
        .clips
        .iter()
        .map(|clip| clip.start.0 + clip.length.0)
        .max()
        .unwrap_or(0);
    ticks_to_secs(end, project.tempo.0)
}

/// Windows of `GAP_WINDOW_SECS` quieter than `SILENCE_DBFS`, merged.
pub(crate) fn silent_gaps(
    channels: &[Vec<f32>],
    sample_rate: u32,
    until_secs: f64,
) -> Vec<GapView> {
    let window = ((GAP_WINDOW_SECS * f64::from(sample_rate)) as usize).max(1);
    let frames = channels.first().map_or(0, Vec::len);
    let end = ((until_secs * f64::from(sample_rate)) as usize).min(frames);
    let secs = |frame: usize| frame as f64 / f64::from(sample_rate);
    let mut gaps: Vec<GapView> = Vec::new();
    let mut start = 0;
    while start + window <= end {
        let mut power = 0.0_f64;
        for channel in channels {
            power += channel[start..start + window]
                .iter()
                .map(|sample| f64::from(*sample) * f64::from(*sample))
                .sum::<f64>();
        }
        let count = (window * channels.len().max(1)) as f64;
        let rms = (power / count).sqrt() as f32;
        if to_db(rms) < SILENCE_DBFS {
            match gaps.last_mut() {
                Some(gap) if (gap.end_secs - secs(start)).abs() < 1e-9 => {
                    gap.end_secs = secs(start + window);
                }
                _ => gaps.push(GapView {
                    start_secs: secs(start),
                    end_secs: secs(start + window),
                }),
            }
        }
        start += window;
    }
    gaps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_merges_silence() {
        let rate = 1_000;
        let mut signal = vec![0.5_f32; 1_000];
        signal[200..400].fill(0.0);
        let gaps = silent_gaps(&[signal], rate, 1.0);
        assert_eq!(gaps.len(), 1);
        assert!((gaps[0].start_secs - 0.2).abs() < 1e-9);
        assert!((gaps[0].end_secs - 0.4).abs() < 1e-9);
    }
}
