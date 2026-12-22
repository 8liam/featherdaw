//! Project overview and compact snapshot.

use std::path::Path;

use studio_core::time::{ticks_per_bar, ticks_per_step};
use studio_core::{
    ChannelKind, ClipSource, DEFAULT_MIXER_VOLUME, DEFAULT_STEREO_SEPARATION, INSERT_NAME_PREFIX,
    LaunchContent, MILLIBELS_PER_DB, MixerTrack, MixerTrackIndex, PPQ, Pattern, PatternLane,
    Project, SampleId, Tick,
};

use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{
    ATLAS_ID, AtlasPatch, AtlasState, PrismWavetables, SLICER_ID, SlicerLoop, imports_wavetables,
};

use super::config::{MICROS_PER_SEC, STEP_OFF, STEP_ON};
use crate::command::{ControllerLinkSpec, LfoShapeSpec, LfoSpec, PointSpec};
use crate::config::SIGNATURE_SEPARATOR;
use crate::model::{LaunchContentView, LaunchSlotView, PerformanceView};
use crate::view::*;

/// End of the last clip.
pub(crate) fn song_length(project: &Project) -> Tick {
    project
        .playlist
        .clips
        .iter()
        .map(|clip| clip.start.saturating_add(clip.length))
        .max()
        .unwrap_or(Tick::ZERO)
}

pub(super) fn info(project: &Project) -> ProjectInfo {
    ProjectInfo {
        name: project.meta.name.clone(),
        tempo_bpm: project.tempo.0,
        swing: project.swing,
        numerator: project.time_signature.numerator,
        denominator: project.time_signature.denominator,
        ppq: PPQ,
        ticks_per_step: ticks_per_step(),
        ticks_per_bar: ticks_per_bar(project.time_signature),
        song_length: song_length(project),
        channels: project.channels.len(),
        patterns: project.patterns.len(),
        clips: project.playlist.clips.len(),
        automation: project.automation.len(),
        mpe: MpeView {
            mode: project.mpe.mode.into(),
            members: project.mpe.members,
            bend_range: project.mpe.bend_range,
        },
    }
}

pub(super) fn snapshot(project: &Project) -> Snapshot {
    Snapshot {
        info: info(project),
        channels: project
            .channels
            .iter()
            .map(|channel| ChannelSummary {
                id: channel.id,
                name: channel.name.clone(),
                source: source_of(project, &channel.kind),
                volume: channel.volume,
                pan: channel.pan,
                muted: channel.muted,
                mixer_track: channel.mixer_track,
                voice: (!channel.voice.is_default()).then(|| channel.voice.into()),
                icon: channel.icon.map(|icon| Some(icon).into()),
                mute_locked: channel.mute_locked,
                loop_steps: channel.loop_steps,
                group: channel.group.clone(),
                slices_secs: channel.processor().map_or_else(Vec::new, slices),
            })
            .collect(),
        patterns: project
            .patterns
            .iter()
            .map(|pattern| pattern_summary(project, pattern))
            .collect(),
        tracks: tracks(project),
        clips: project.playlist.clips.iter().map(clip_summary).collect(),
        mixer: mixer(project),
        automation: project
            .automation
            .iter()
            .map(|envelope| AutomationSummary {
                id: envelope.id,
                name: envelope.name.clone(),
                target: envelope.target.into(),
                points: envelope.points.len(),
                length: envelope
                    .points
                    .last()
                    .map_or(Tick::ZERO, |point| point.time),
                pattern: envelope.pattern,
            })
            .collect(),
        markers: project
            .playlist
            .markers
            .iter()
            .map(|marker| MarkerSummary {
                id: marker.id,
                at: marker.at,
                name: marker.name.clone(),
                action: marker.action.into(),
                signature: marker.signature.map(|signature| {
                    format!(
                        "{}{SIGNATURE_SEPARATOR}{}",
                        signature.numerator, signature.denominator
                    )
                }),
            })
            .collect(),
        loop_region: project.playlist.loop_region.map(|region| LoopRegionView {
            start: region.start,
            end: region.end,
        }),
        controllers: project.controllers.iter().map(controller_view).collect(),
        takes: project.takes.iter().map(take_group).collect(),
        performance: (!project.performance.is_default()).then(|| performance(project)),
    }
}

fn performance(project: &Project) -> PerformanceView {
    let slots = project.performance.slots.iter();
    PerformanceView {
        enabled: project.performance.enabled,
        quantize: project.performance.quantize.into(),
        slots: slots
            .filter_map(|slot| {
                let content = match slot.content {
                    LaunchContent::Stop => LaunchContentView::Stop,
                    LaunchContent::Clip { source, length } => match source {
                        ClipSource::Pattern { pattern, .. } => {
                            LaunchContentView::Pattern { pattern, length }
                        }
                        ClipSource::Audio { channel, .. } => {
                            LaunchContentView::Audio { channel, length }
                        }
                        // The model never puts automation in a slot.
                        ClipSource::Automation { .. } => return None,
                    },
                };
                Some(LaunchSlotView {
                    track: slot.track,
                    scene: slot.scene,
                    content,
                    mode: slot.mode.into(),
                    key: slot.key,
                })
            })
            .collect(),
    }
}

fn take_group(group: &studio_core::TakeGroup) -> TakeGroupView {
    let source = match &group.source {
        studio_core::TakeSource::Notes { pattern, takes } => TakeSourceView::Notes {
            pattern: *pattern,
            note_counts: takes
                .iter()
                .map(|take| take.lanes.iter().map(|lane| lane.notes.len()).sum())
                .collect(),
        },
        studio_core::TakeSource::Audio { clips } => TakeSourceView::Audio {
            clips: clips.clone(),
        },
    };
    TakeGroupView {
        id: group.id.0,
        active: group.active,
        source,
    }
}

fn file_name(project: &Project, id: SampleId) -> Option<String> {
    let sample = project.sample(id)?;
    let name = sample.path.file_name().map(Path::new)?;
    Some(name.to_string_lossy().into_owned())
}

fn source_of(project: &Project, kind: &ChannelKind) -> ChannelSource {
    match kind {
        ChannelKind::Sampler { sample, root_key } => ChannelSource::Sampler {
            sample: sample.and_then(|id| file_name(project, id)),
            root_key: *root_key,
        },
        ChannelKind::AudioClip { sample } => ChannelSource::AudioClip {
            sample: file_name(project, *sample),
        },
        ChannelKind::Instrument { processor } => ChannelSource::Instrument {
            processor: processor.processor.0.clone(),
            layers: atlas_layers(processor),
            sandbox: processor.sandbox,
        },
        ChannelKind::Layer { children } => ChannelSource::Layer {
            children: children.clone(),
        },
    }
}

/// Slice starts of a Loop Slicer in seconds, rounded to a microsecond, which
/// still names the same frame. Empty for any other processor.
fn slices(config: &ProcessorConfig) -> Vec<f64> {
    if config.processor.as_str() != SLICER_ID {
        return Vec::new();
    }
    SlicerLoop::from_blob(&config.state.blob).map_or_else(Vec::new, |layout| {
        let rate = f64::from(layout.sample_rate);
        layout
            .starts
            .iter()
            .map(|start| (*start as f64 / rate * MICROS_PER_SEC).round() / MICROS_PER_SEC)
            .collect()
    })
}

/// Layer patch labels of an Atlas, the wavetable file names of Prism's
/// and Wavetable's oscillators, empty for any other processor.
fn atlas_layers(config: &ProcessorConfig) -> Vec<Option<String>> {
    if imports_wavetables(config.processor.as_str()) {
        let tables = PrismWavetables::from_blob(&config.state.blob).unwrap_or_default();
        return [tables.a, tables.b]
            .into_iter()
            .map(|file| {
                file.map(|file| {
                    Path::new(&file)
                        .file_name()
                        .map_or(file.clone(), |name| name.to_string_lossy().into_owned())
                })
            })
            .collect();
    }
    if config.processor.as_str() != ATLAS_ID {
        return Vec::new();
    }
    AtlasState::from_blob(&config.state.blob).map_or_else(
        |_| Vec::new(),
        |state| {
            state
                .layers
                .iter()
                .map(|layer| layer.as_ref().map(AtlasPatch::label))
                .collect()
        },
    )
}

fn pattern_summary(project: &Project, pattern: &Pattern) -> PatternSummary {
    let length = pattern.length_ticks(project.time_signature);
    PatternSummary {
        id: pattern.id,
        name: pattern.name.clone(),
        length,
        lanes: pattern
            .lanes
            .iter()
            .map(|lane| LaneSummary {
                channel: lane.channel,
                notes: lane.notes.len(),
                steps: steps_of(project, lane, length),
                key_range: lane
                    .notes
                    .iter()
                    .map(|note| note.key)
                    .min()
                    .zip(lane.notes.iter().map(|note| note.key).max()),
            })
            .collect(),
    }
}

/// The lane as a step grid, when every note is one step long at the
/// channel's root key and starts on a step.
fn steps_of(project: &Project, lane: &PatternLane, length: Tick) -> Option<String> {
    let ChannelKind::Sampler { .. } = project.channel(lane.channel)?.kind else {
        return None;
    };
    // Pitched or shifted steps, as the graph editor makes, are still steps.
    if !studio_core::rack::plain_lane(&lane.notes) {
        return None;
    }
    let step = ticks_per_step().0.max(1);
    let count = usize::try_from(length.0.div_ceil(step)).ok()?;
    let mut grid = vec![STEP_OFF; count];
    for note in &lane.notes {
        let index = usize::try_from(studio_core::rack::step_cell(note)?).ok()?;
        if let Some(cell) = grid.get_mut(index) {
            *cell = STEP_ON;
        }
    }
    Some(grid.into_iter().collect())
}

fn tracks(project: &Project) -> Vec<TrackSummary> {
    project
        .playlist
        .tracks
        .iter()
        .map(|track| TrackSummary {
            id: track.id,
            name: track.name.clone(),
            muted: track.muted,
            mode: track.mode.into(),
            mute_locked: track.mute_locked,
            icon: track.icon.map(|icon| Some(icon).into()),
            grouped: track.grouped,
            clips: project
                .playlist
                .clips
                .iter()
                .filter(|clip| clip.track == track.id)
                .count(),
        })
        .collect()
}

pub(crate) fn clip_source(source: ClipSource) -> ClipSourceView {
    match source {
        ClipSource::Pattern { pattern, offset } => ClipSourceView::Pattern { pattern, offset },
        ClipSource::Audio {
            channel,
            offset_frames,
            ..
        } => ClipSourceView::Audio {
            channel,
            offset_frames,
        },
        ClipSource::Automation { automation, offset } => {
            ClipSourceView::Automation { automation, offset }
        }
    }
}

pub(crate) fn clip_summary(clip: &studio_core::Clip) -> ClipSummary {
    ClipSummary {
        id: clip.id,
        track: clip.track,
        start: clip.start,
        length: clip.length,
        muted: clip.muted,
        source: clip_source(clip.source),
        audio: audio_view(clip.source),
    }
}

fn audio_view(source: ClipSource) -> Option<crate::view::AudioClipView> {
    let ClipSource::Audio { audio, .. } = source else {
        return None;
    };
    (!audio.is_default()).then(|| crate::view::AudioClipView {
        fade_in: audio.fade_in,
        fade_out: audio.fade_out,
        fade_in_curve: audio.fade_in_curve.into(),
        fade_out_curve: audio.fade_out_curve.into(),
        pitch_cents: audio.pitch_cents,
        stretch: audio.stretch.into(),
        reverse: audio.reverse,
        varispeed: audio.varispeed,
        gain_db: f32::from(audio.gain_millibels) / MILLIBELS_PER_DB,
        stretch_mode: audio.stretch_mode.into(),
        source_bpm: audio.source_bpm().map(|bpm| bpm.0),
    })
}

/// Whether an insert is untouched: default settings and nothing feeds it.
fn is_unused(project: &Project, index: usize, track: &MixerTrack) -> bool {
    let target = MixerTrackIndex(u16::try_from(index).unwrap_or(u16::MAX));
    let fed = project.channels.iter().any(|ch| ch.mixer_track == target)
        || project
            .mixer
            .tracks
            .iter()
            .enumerate()
            .any(|(from, strip)| {
                from != index
                    && (strip.route_to == target
                        || strip.sends.iter().any(|send| send.to == target))
            });
    !fed && track.name == format!("{INSERT_NAME_PREFIX} {index}")
        && track.volume == DEFAULT_MIXER_VOLUME
        && track.pan == 0.0
        && !track.muted
        && !track.solo
        && track.route_to == MixerTrackIndex::MASTER
        && track.effects.is_empty()
        && track.sends.is_empty()
        && !track.phase_inverted
        && !track.swap_stereo
        && track.stereo_separation == DEFAULT_STEREO_SEPARATION
        && !track.effects_bypassed
        && !track.armed
        && track.input.is_none()
        && track.monitor.is_off()
        && !track.record_wet
        && track.icon.is_none()
}

pub(super) fn effect_summary(slot: &studio_core::EffectSlot) -> EffectSummary {
    EffectSummary {
        slot: slot.id,
        processor: slot.processor.processor.0.clone(),
        enabled: slot.enabled,
        mix: slot.mix,
        name: slot.name.clone(),
        sandbox: slot.processor.sandbox,
    }
}

fn mixer(project: &Project) -> Vec<MixerSummary> {
    project
        .mixer
        .tracks
        .iter()
        .enumerate()
        .filter(|(index, track)| *index == 0 || !is_unused(project, *index, track))
        .map(|(index, track)| MixerSummary {
            index: MixerTrackIndex(u16::try_from(index).unwrap_or(u16::MAX)),
            name: track.name.clone(),
            volume: track.volume,
            pan: track.pan,
            muted: track.muted,
            solo: track.solo,
            route_to: track.route_to,
            tools: MixerTrackTools::from(track),
            effects: track.effects.iter().map(effect_summary).collect(),
            sends: track
                .sends
                .iter()
                .map(|send| (send.to, send.level))
                .collect(),
            sidechain_sends: track
                .sends
                .iter()
                .filter(|send| send.sidechain)
                .map(|send| send.to)
                .collect(),
        })
        .collect()
}

fn controller_view(controller: &studio_core::Controller) -> ControllerView {
    use studio_core::ControllerKind;

    let kind = match &controller.kind {
        ControllerKind::Peak(peak) => ControllerKindView::Peak {
            source: peak.source,
            base: peak.base,
            volume: peak.volume,
            tension: peak.tension,
            attack_ms: peak.attack_ms,
            release_ms: peak.release_ms,
        },
        ControllerKind::Envelope(envelope) => ControllerKindView::Envelope {
            channel: envelope.channel,
            points: envelope
                .points
                .iter()
                .map(|point| PointSpec {
                    time: point.time,
                    value: point.value,
                    curve: Some(point.shape.into()),
                    tension: Some(point.tension),
                })
                .collect(),
            sustain: envelope.sustain,
        },
        ControllerKind::Keyboard(keyboard) => ControllerKindView::Keyboard {
            channel: keyboard.channel,
            key_low: keyboard.key_low,
            key_high: keyboard.key_high,
        },
        ControllerKind::Formula(formula) => ControllerKindView::Formula {
            expression: formula.expression.clone(),
            a: formula.a,
            b: formula.b,
            c: formula.c,
        },
        ControllerKind::Xy(xy) => ControllerKindView::Xy { x: xy.x, y: xy.y },
    };
    ControllerView {
        id: controller.id,
        name: controller.name.clone(),
        kind,
        lfo: controller.kind.lfo().map(|lfo| LfoSpec {
            shape: match lfo.shape {
                studio_core::LfoShape::Sine => LfoShapeSpec::Sine,
                studio_core::LfoShape::Triangle => LfoShapeSpec::Triangle,
                studio_core::LfoShape::Saw => LfoShapeSpec::Saw,
                studio_core::LfoShape::Square => LfoShapeSpec::Square,
            },
            speed_hz: Some(lfo.speed_hz),
            sync_beats: lfo.sync_beats,
            amount: lfo.amount,
        }),
        targets: controller
            .targets
            .iter()
            .map(|link| ControllerLinkSpec {
                target: link.target.into(),
                output: link.output,
                min: Some(link.min),
                max: Some(link.max),
                curve: Some(link.curve),
            })
            .collect(),
    }
}
