//! Turns a project into the snapshot the engine plays.

use std::collections::{HashMap, HashSet};

use std::sync::Arc;

use studio_core::{
    ACCENT_VELOCITY_BOOST, AudioClipParams, Bpm, ChannelId, ChannelKind, ClipNeighbors, ClipSource,
    CurveKey, DEFAULT_ROOT_KEY, MAX_EFFECT_SLOTS, MAX_MIXER_SENDS, MixerTrackIndex,
    PlaylistTrackId, ProcessorKey, Project, RenderAutomation, RenderAutomationTarget,
    RenderChannel, RenderClip, RenderClipAudio, RenderClipKind, RenderCurve, RenderEffect,
    RenderMixerTrack, RenderNote, RenderPattern, RenderSend, RenderSong, RenderStereo,
    STEREO_SEPARATION_MAX, STEREO_SEPARATION_MIN, STRETCH_UNITY_PPM, SampleBuffer, SampleId,
    SamplePool, TempoMap, Tick,
};

use studio_core::rack::{channel_steps, swung_start};
use studio_core::time::step_to_tick;

use super::automation::{compile_automation, compile_controllers};
use super::stretch_cache;
use crate::processors::ProcessorSlots;

/// Builds the render snapshot of a project. `slots` says which engine slot
/// holds each instrument and effect; processors without one are silent.
pub fn compile_song(project: &Project, pool: &SamplePool, slots: &ProcessorSlots) -> RenderSong {
    let channel_indices: HashMap<_, _> = project
        .channels
        .iter()
        .enumerate()
        .map(|(index, channel)| (channel.id, index as u32))
        .collect();
    let pattern_indices: HashMap<_, _> = project
        .patterns
        .iter()
        .enumerate()
        .map(|(index, pattern)| (pattern.id, index as u32))
        .collect();
    let audible_tracks = audible_tracks(project);
    let players = note_players(project, &channel_indices);
    let channels = project
        .channels
        .iter()
        .map(|channel| {
            let (sample, root_key) = match channel.kind {
                ChannelKind::Sampler { sample, root_key } => (sample, root_key),
                ChannelKind::AudioClip { sample } => (Some(sample), DEFAULT_ROOT_KEY),
                ChannelKind::Instrument { .. } | ChannelKind::Layer { .. } => {
                    (None, DEFAULT_ROOT_KEY)
                }
            };
            let instrument = matches!(channel.kind, ChannelKind::Instrument { .. })
                .then(|| slots.get(ProcessorKey::Channel(channel.id)))
                .flatten();
            RenderChannel {
                sample: sample.and_then(|id| pool.get(id)).cloned(),
                root_key,
                volume: channel.volume,
                pan: channel.pan,
                muted: channel.muted,
                pitch: 0.0,
                mixer_track: channel.mixer_track.0,
                instrument,
                voice: channel.voice.clamped(),
                children: match channel.kind {
                    ChannelKind::Layer { .. } => {
                        players.get(&channel.id).cloned().unwrap_or_default()
                    }
                    _ => Vec::new(),
                },
            }
        })
        .collect();
    let mut curves: Vec<RenderCurve> = Vec::new();
    let mut patterns: Vec<RenderPattern> = project
        .patterns
        .iter()
        .map(|pattern| {
            let length = pattern.length_ticks(project.time_signature);
            let mut notes = Vec::new();
            for lane in &pattern.lanes {
                let Some(players) = players.get(&lane.channel) else {
                    continue;
                };
                let lane_loop = lane_loop_ticks(project, lane.channel, length);
                for note in &lane.notes {
                    if note.muted {
                        continue;
                    }
                    // A channel shorter than the pattern repeats its first
                    // steps; notes past its loop stay silent.
                    let offsets: Vec<Tick> = match lane_loop {
                        None => vec![Tick::ZERO],
                        Some(every) if note.start < every => (0..)
                            .map(|n: u64| Tick(every.0.saturating_mul(n)))
                            .take_while(|at| note.start.saturating_add(*at) < length)
                            .collect(),
                        Some(_) => Vec::new(),
                    };
                    let velocity = if note.expr.accent {
                        (note.velocity + ACCENT_VELOCITY_BOOST).min(1.0)
                    } else {
                        note.velocity
                    };
                    let curve = note.expr.curves.as_ref().map(|shared| {
                        curves.push(RenderCurve {
                            key: CurveKey {
                                pattern: pattern.id,
                                channel: lane.channel,
                                note: note.id,
                            },
                            curves: Arc::clone(shared),
                        });
                        curves.len() as u32 - 1
                    });
                    for offset in offsets {
                        let start = note.start.saturating_add(offset);
                        for &channel in players {
                            // Each player follows its own share of the swing.
                            let mix = project
                                .channels
                                .get(channel as usize)
                                .map_or(0.0, |player| player.voice.clamped().swing_mix);
                            let swung = swung_start(start, project.swing * mix);
                            notes.push(RenderNote {
                                // Swing never pushes a step out of the loop.
                                start: if swung < length { swung } else { start },
                                length: note.length,
                                channel,
                                key: note.key,
                                velocity,
                                release: note.expr.release,
                                pan: note.pan,
                                glide: note.expr.glide,
                                fine_pitch: note.expr.fine_pitch,
                                curve,
                            });
                        }
                    }
                }
            }
            notes.sort_by_key(|note| note.start);
            RenderPattern { length, notes }
        })
        .collect();
    sort_curves(&mut curves, &mut patterns);
    let mut buffers = ClipBuffers::default();
    let neighbors = ClipNeighbors::new(&project.playlist.clips);
    let mut clips: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| !clip.muted && audible_tracks.contains(&clip.track))
        .filter_map(|clip| {
            let kind = match clip.source {
                ClipSource::Pattern { pattern, offset } => RenderClipKind::Pattern {
                    pattern: *pattern_indices.get(&pattern)?,
                    offset,
                },
                ClipSource::Audio {
                    channel,
                    offset_frames,
                    audio,
                } => RenderClipKind::Audio {
                    channel: *channel_indices.get(&channel)?,
                    offset_frames,
                    audio: RenderClipAudio {
                        buffer: buffers.prepare(project, pool, channel, audio),
                        fades: neighbors.fades(clip).unwrap_or_default(),
                        buffer_ppm: buffer_ppm(audio, project.tempo),
                        speed_ppm: speed_ppm(audio, project.tempo),
                        gain_millibels: audio.gain_millibels,
                        reverse: audio.reverse,
                    },
                },
                ClipSource::Automation { .. } => return None,
            };
            Some(RenderClip {
                start: clip.start,
                end: clip.start.saturating_add(clip.length),
                kind,
            })
        })
        .collect();
    clips.sort_by_key(|clip| clip.start);
    let automation = compile_automation(
        project,
        &channel_indices,
        |clip| !clip.muted && audible_tracks.contains(&clip.track),
        slots,
    );
    let tempo_map = tempo_map_of(project, &automation);
    let automation_end = automation
        .iter()
        .filter_map(|lane| lane.spans.last())
        .map(|span| span.end);
    let song_length = clips
        .iter()
        .map(|clip| clip.end)
        .chain(automation_end)
        .max()
        .unwrap_or(Tick::ZERO);

    RenderSong {
        tempo: project.tempo,
        time_signature: project.time_signature,
        channels,
        patterns,
        clips,
        mixer: compile_mixer(project, slots),
        song_length,
        loop_region: project.playlist.loop_region,
        markers: compile_markers(&project.playlist.markers),
        automation,
        tempo_map,
        clip_buffers: buffers.buffers,
        controllers: compile_controllers(project, &channel_indices, slots),
        curves,
    }
}

/// Puts `curves` in key order, for lookups on the audio thread, and points
/// the notes at their new places.
fn sort_curves(curves: &mut [RenderCurve], patterns: &mut [RenderPattern]) {
    let mut order: Vec<usize> = (0..curves.len()).collect();
    order.sort_by_key(|&index| curves[index].key);
    let mut places = vec![0; curves.len()];
    for (place, &index) in order.iter().enumerate() {
        places[index] = place as u32;
    }
    curves.sort_by_key(|curve| curve.key);
    for note in patterns.iter_mut().flat_map(|pattern| &mut pattern.notes) {
        note.curve = note.curve.map(|index| places[index as usize]);
    }
}

/// How often a channel's lane repeats in a pattern `length` long: its loop
/// length when it sets one shorter than the pattern.
fn lane_loop_ticks(project: &Project, channel: ChannelId, length: Tick) -> Option<Tick> {
    let channel = project.channel(channel)?;
    channel.loop_steps?;
    let pattern = u32::try_from(
        length
            .0
            .div_ceil(studio_core::time::ticks_per_step().0.max(1)),
    )
    .unwrap_or(u32::MAX);
    let every = step_to_tick(u64::from(channel_steps(channel, pattern)));
    (every < length && every > Tick::ZERO).then_some(every)
}

/// Prepared audio frames per sample frame, in parts per million.
fn buffer_ppm(audio: AudioClipParams, tempo: Bpm) -> u32 {
    (audio.buffer_ratio(tempo) * f64::from(STRETCH_UNITY_PPM)).round() as u32
}

/// Playback speed of the prepared audio, in parts per million.
fn speed_ppm(audio: AudioClipParams, tempo: Bpm) -> u32 {
    (audio.speed(tempo) * f64::from(STRETCH_UNITY_PPM)).round() as u32
}

/// The stretched or reversed clip buffers `compile_song` would have to make
/// because the cache lacks them. Run them off the UI thread, then compile:
/// the compile then finds them ready. Empty when there are more than the
/// cache holds, so such a compile stretches inline as before.
pub fn pending_stretches(
    project: &Project,
    pool: &SamplePool,
) -> Vec<stretch_cache::PendingStretch> {
    let audible_tracks = audible_tracks(project);
    let mut seen = HashSet::new();
    let pending: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| !clip.muted && audible_tracks.contains(&clip.track))
        .filter_map(|clip| match clip.source {
            ClipSource::Audio { channel, audio, .. } => Some((channel, audio)),
            _ => None,
        })
        .filter_map(|(channel, audio)| {
            let ratio_ppm = buffer_ppm(audio, project.tempo);
            if ratio_ppm == STRETCH_UNITY_PPM && !audio.reverse {
                return None;
            }
            let ChannelKind::AudioClip { sample } = project.channel(channel)?.kind else {
                return None;
            };
            if !seen.insert((sample, ratio_ppm, audio.reverse)) {
                return None;
            }
            stretch_cache::pending(sample, pool.get(sample)?, ratio_ppm, audio.reverse)
        })
        .collect();
    match stretch_cache::fits(pending.len()) {
        true => pending,
        false => Vec::new(),
    }
}

/// Stretched or reversed clip audio of one snapshot, one buffer per sample,
/// ratio and direction.
#[derive(Default)]
struct ClipBuffers {
    buffers: Vec<Arc<SampleBuffer>>,
    indices: HashMap<(SampleId, u32, bool), u32>,
}

impl ClipBuffers {
    /// The buffer index for an audio clip of `channel`, or `None` when it
    /// plays the sample as it is or the sample is not loaded.
    fn prepare(
        &mut self,
        project: &Project,
        pool: &SamplePool,
        channel: ChannelId,
        audio: AudioClipParams,
    ) -> Option<u32> {
        let ratio_ppm = buffer_ppm(audio, project.tempo);
        if ratio_ppm == STRETCH_UNITY_PPM && !audio.reverse {
            return None;
        }
        let ChannelKind::AudioClip { sample } = project.channel(channel)?.kind else {
            return None;
        };
        let key = (sample, ratio_ppm, audio.reverse);
        if let Some(&index) = self.indices.get(&key) {
            return Some(index);
        }
        let source = pool.get(sample)?;
        let index = u32::try_from(self.buffers.len()).ok()?;
        self.buffers.push(stretch_cache::stretched(
            sample,
            source,
            ratio_ppm,
            audio.reverse,
        ));
        self.indices.insert(key, index);
        Some(index)
    }
}

/// Song seconds for each tick, following the project's tempo automation as
/// the engine plays it in song mode. For the toolbar, ruler and exports.
pub fn tempo_map(project: &Project) -> TempoMap {
    let audible_tracks = audible_tracks(project);
    let automation = compile_automation(
        project,
        &HashMap::new(),
        |clip| !clip.muted && audible_tracks.contains(&clip.track),
        &ProcessorSlots::default(),
    );
    tempo_map_of(project, &automation)
}

fn tempo_map_of(project: &Project, automation: &[RenderAutomation]) -> TempoMap {
    let lane = automation
        .iter()
        .find(|lane| lane.target == RenderAutomationTarget::Tempo);
    TempoMap::new(project.tempo, lane)
}

/// The channel indices that play the notes of each channel's lanes: the
/// channel itself, or for a layer channel its children. A layer never plays
/// another layer or itself, and ids of deleted children are skipped.
fn note_players(
    project: &Project,
    indices: &HashMap<ChannelId, u32>,
) -> HashMap<ChannelId, Vec<u32>> {
    project
        .channels
        .iter()
        .filter_map(|channel| {
            let own = *indices.get(&channel.id)?;
            let players = match &channel.kind {
                ChannelKind::Layer { children } => children
                    .iter()
                    .filter(|child| **child != channel.id)
                    .filter(|child| {
                        project
                            .channel(**child)
                            .is_some_and(|child| !matches!(child.kind, ChannelKind::Layer { .. }))
                    })
                    .filter_map(|child| indices.get(child).copied())
                    .collect(),
                _ => vec![own],
            };
            Some((channel.id, players))
        })
        .collect()
}

pub(super) fn audible_tracks(project: &Project) -> HashSet<PlaylistTrackId> {
    project
        .playlist
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .map(|track| track.id)
        .collect()
}

/// The effects of a track that reach the engine: those with an engine
/// slot, in chain order. The FX master switch skips the chain but keeps each
/// slot's own state.
fn chain(
    track: &studio_core::MixerTrack,
    slots: &ProcessorSlots,
) -> impl Iterator<Item = (studio_core::EffectSlotId, RenderEffect)> {
    track
        .effects
        .iter()
        .filter(|_| !track.effects_bypassed)
        .filter_map(|effect| {
            let slot = slots.get(ProcessorKey::Effect(effect.id))?;
            let render = RenderEffect {
                slot,
                mix: effect.mix.clamp(0.0, 1.0),
                enabled: effect.enabled,
            };
            Some((effect.id, render))
        })
        .take(MAX_EFFECT_SLOTS)
}

/// Effects that have an engine slot, packed in chain order. Disabled ones
/// stay in place, so switching them on or off fades.
fn compile_effects(
    track: &studio_core::MixerTrack,
    slots: &ProcessorSlots,
) -> [Option<RenderEffect>; MAX_EFFECT_SLOTS] {
    let mut effects = [None; MAX_EFFECT_SLOTS];
    for (target, (_, effect)) in effects.iter_mut().zip(chain(track, slots)) {
        *target = Some(effect);
    }
    effects
}

/// The mixer track number and chain position of effect `slot` in the
/// snapshot, if it reaches the engine.
pub(crate) fn effect_position(
    project: &Project,
    slot: studio_core::EffectSlotId,
    slots: &ProcessorSlots,
) -> Option<(u16, u8)> {
    project
        .mixer
        .tracks
        .iter()
        .enumerate()
        .find_map(|(track, strip)| {
            let index = chain(strip, slots).position(|(id, _)| id == slot)?;
            Some((u16::try_from(track).ok()?, u8::try_from(index).ok()?))
        })
}

/// Copies the sends, or drops them all if the routing breaks a rule. Edits and
/// loading keep the routing valid, so this only guards against bugs.
fn compile_sends(project: &Project, mixer: &mut [RenderMixerTrack]) {
    if let Err(error) = project.mixer.check_routing() {
        tracing::warn!(%error, "invalid mixer routing: sends dropped");
        return;
    }
    for (track, compiled) in project.mixer.tracks.iter().zip(mixer.iter_mut()) {
        let sends = track.sends.iter().map(|send| RenderSend {
            to: send.to.0,
            level: send.level,
            sidechain: send.sidechain,
        });
        for (target, send) in compiled.sends.iter_mut().zip(sends) {
            *target = Some(send);
        }
    }
}

fn compile_mixer(project: &Project, slots: &ProcessorSlots) -> Vec<RenderMixerTrack> {
    // Track numbers are used by channels, meters, and live controls.
    let mut mixer: Vec<_> = project
        .mixer
        .tracks
        .iter()
        .map(|track| RenderMixerTrack {
            volume: track.volume,
            pan: track.pan,
            muted: track.muted,
            solo: track.solo,
            route_to: track.route_to.0,
            effects: compile_effects(track, slots),
            sends: [None; MAX_MIXER_SENDS],
            stereo: RenderStereo {
                phase_inverted: track.phase_inverted,
                swap: track.swap_stereo,
                separation: track
                    .stereo_separation
                    .clamp(STEREO_SEPARATION_MIN, STEREO_SEPARATION_MAX),
            },
        })
        .collect();
    compile_sends(project, &mut mixer);
    let master = MixerTrackIndex::MASTER.0;
    if let Some(track) = mixer.first_mut() {
        track.route_to = master;
    }
    for (index, track) in mixer.iter_mut().enumerate().skip(1) {
        let route = &mut track.route_to;
        if usize::from(*route) >= project.mixer.tracks.len() {
            tracing::warn!(
                track = index,
                target = *route,
                "invalid mixer route sent to master"
            );
            *route = master;
        }
    }
    // Walk each chain once. Reaching a track in the current walk closes a cycle.
    let mut walks = vec![0; mixer.len()];
    for start in 1..mixer.len() {
        let mut index = start;
        while index != usize::from(master) && walks[index] == 0 {
            walks[index] = start;
            let next = usize::from(mixer[index].route_to);
            if walks[next] == start {
                tracing::warn!(
                    track = index,
                    target = next,
                    "cyclic mixer route sent to master"
                );
                mixer[index].route_to = master;
                break;
            }
            index = next;
        }
    }
    mixer
}

#[cfg(test)]
mod tests;

/// Markers with an action, as playback meets them. A skip marker jumps to
/// the next marker after it; with none after it, it does nothing.
fn compile_markers(markers: &[studio_core::TimeMarker]) -> Vec<studio_core::RenderMarker> {
    markers
        .iter()
        .filter_map(|marker| {
            let action = match marker.action {
                studio_core::MarkerAction::None => return None,
                studio_core::MarkerAction::Pause => studio_core::RenderMarkerAction::Pause,
                studio_core::MarkerAction::Skip => studio_core::RenderMarkerAction::Skip {
                    to: markers
                        .iter()
                        .map(|next| next.at)
                        .find(|at| *at > marker.at)?,
                },
            };
            Some(studio_core::RenderMarker {
                at: marker.at,
                action,
            })
        })
        .collect()
}
