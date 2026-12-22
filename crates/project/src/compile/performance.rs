//! Resolves the launch grid for the engine.

use std::collections::HashSet;

use studio_core::audio::{RenderLaunchContent, RenderLaunchSlot, RenderPerformance};
use studio_core::time::ticks_per_beat;
use studio_core::{
    ChannelKind, ClipSource, LaunchContent, PlaylistTrackId, Project, RenderClipKind,
    RenderPattern, SamplePool, Tick,
};

const SECONDS_PER_MINUTE: f64 = 60.0;

/// The launch grid with every source resolved. Slots whose source is gone
/// are left out, and so is every slot while the mode is off.
pub(super) fn compile_performance(
    project: &Project,
    pool: &SamplePool,
    audible_tracks: &HashSet<PlaylistTrackId>,
    mut resolve: impl FnMut(ClipSource) -> Option<RenderClipKind>,
    patterns: &[RenderPattern],
) -> RenderPerformance {
    let performance = &project.performance;
    if !performance.enabled {
        return RenderPerformance::default();
    }
    let slots = performance
        .slots
        .iter()
        .filter_map(|slot| {
            let content = match slot.content {
                LaunchContent::Stop => RenderLaunchContent::Stop,
                LaunchContent::Clip { source, length } => {
                    let kind = resolve(source)?;
                    let length = length.unwrap_or_else(|| match kind {
                        RenderClipKind::Pattern { pattern, .. } => patterns
                            .get(pattern as usize)
                            .map_or(Tick::ZERO, |pattern| pattern.length),
                        RenderClipKind::Audio { .. } => audio_length(project, pool, source),
                    });
                    RenderLaunchContent::Clip { kind, length }
                }
            };
            Some(RenderLaunchSlot {
                track: slot.track,
                scene: slot.scene,
                mode: slot.mode,
                muted: !audible_tracks.contains(&slot.track),
                content,
            })
        })
        .collect();
    RenderPerformance {
        enabled: true,
        quantize: performance.quantize,
        slots,
    }
}

/// Loop length of an audio source: what is left of its sample after the
/// offset, rounded to whole beats so it stays on the grid. At least a beat.
fn audio_length(project: &Project, pool: &SamplePool, source: ClipSource) -> Tick {
    let beat = ticks_per_beat();
    let ClipSource::Audio {
        channel,
        offset_frames,
        audio,
    } = source
    else {
        return beat;
    };
    let sample = project
        .channel(channel)
        .and_then(|channel| match channel.kind {
            ChannelKind::AudioClip { sample } => pool.get(sample),
            _ => None,
        });
    let Some(sample) = sample else {
        return beat;
    };
    let frames = (sample.frames as u64).saturating_sub(offset_frames);
    let seconds = frames as f64 / f64::from(sample.sample_rate.max(1));
    let minutes = seconds * audio.time_ratio(project.tempo) / SECONDS_PER_MINUTE;
    let beats = (minutes * project.tempo.0).round().max(1.0) as u64;
    Tick(beats.saturating_mul(beat.0))
}
