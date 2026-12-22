//! Performance mode from the UI side: pressing slots, and recording what was
//! launched into the playlist.

use std::collections::HashMap;

use gpui::{App, Context};
use studio_core::audio::{LaunchPlaying, LaunchSpan, LaunchState, LaunchTarget};
use studio_core::time::frames_per_tick;
use studio_core::{
    Bpm, Clip, ClipId, ClipSource, Edit, EditLabel, EngineCommand, LaunchContent, LaunchQuantize,
    LaunchSlot, PlaylistTrackId, Project, Tick, labels, stretched_frames,
};

use super::config::{KEY_LEARNED_HINT, LAUNCH_LEARN_HINT};
use super::types::{EngineBridge, Stretch};
use crate::app_state::AppState;

/// Launches being recorded.
#[derive(Debug, Clone, Default)]
pub(crate) struct LaunchCapture {
    /// Playhead when recording was turned on.
    from: Tick,
    /// Clips that already played then. They are recorded from `from` on.
    carried: Vec<(PlaylistTrackId, LaunchPlaying)>,
    /// Launches of the engine's log already taken.
    seen: u64,
    /// What each cell held last, so a slot cleared mid-take is still recorded.
    slots: HashMap<(PlaylistTrackId, u8), LaunchSlot>,
    spans: Vec<LaunchSpan>,
}

impl LaunchCapture {
    /// Takes the launches that ended since the last call.
    fn take_ended(&mut self, launch: &LaunchState) {
        self.spans.extend(launch.ended_since(self.seen));
        self.seen = launch.ended_count;
    }

    fn remember_slots(&mut self, project: &Project) {
        let slots = project.performance.slots.iter();
        self.slots.extend(slots.map(|slot| (slot.cell(), *slot)));
    }

    /// When `span` starts to count.
    fn from(&self, span: &LaunchSpan) -> Tick {
        let carried = self.carried.iter().any(|(track, playing)| {
            (*track, playing.scene, playing.start) == (span.track, span.scene, span.start)
        });
        if carried { self.from } else { span.start }
    }

    /// The playlist clips of everything recorded, without ids.
    fn clips(&self, project: &Project, sample_rate: u32) -> Vec<Clip> {
        let mut clips = Vec::new();
        for span in &self.spans {
            if project.track(span.track).is_none() {
                continue;
            }
            if let Some(slot) = self.slots.get(&(span.track, span.scene))
                && let LaunchContent::Clip { source, .. } = slot.content
            {
                span_clips(
                    project,
                    span,
                    self.from(span),
                    source,
                    sample_rate,
                    &mut clips,
                );
            }
        }
        clips
    }
}

/// Lays a launch out as clips from `from` to its end: one clip when the
/// pattern repeats inside a clip just like the loop did, else one per pass.
fn span_clips(
    project: &Project,
    span: &LaunchSpan,
    from: Tick,
    source: ClipSource,
    sample_rate: u32,
    clips: &mut Vec<Clip>,
) {
    let loop_ticks = span.length.0.max(1);
    let from = from.max(span.start);
    let repeats_itself = match source {
        ClipSource::Pattern { pattern, .. } => project.pattern(pattern).is_some_and(|pattern| {
            let length = pattern.length_ticks(project.time_signature).0.max(1);
            loop_ticks.is_multiple_of(length)
        }),
        _ => false,
    };
    let mut start = from;
    while start < span.end {
        let inside = (start.0 - span.start.0) % loop_ticks;
        let end = if repeats_itself {
            span.end
        } else {
            Tick(start.0 + loop_ticks - inside).min(span.end)
        };
        clips.push(Clip {
            id: Default::default(),
            track: span.track,
            start,
            length: Tick(end.0 - start.0),
            source: skip(source, Tick(inside), project.tempo, sample_rate),
            muted: false,
        });
        start = end;
    }
}

/// `source` with its first `ticks` left out.
fn skip(source: ClipSource, ticks: Tick, tempo: Bpm, sample_rate: u32) -> ClipSource {
    match source {
        ClipSource::Pattern { pattern, offset } => ClipSource::Pattern {
            pattern,
            offset: Tick(offset.0 + ticks.0),
        },
        ClipSource::Audio {
            channel,
            offset_frames,
            audio,
        } => {
            let skipped = stretched_frames(
                ticks,
                frames_per_tick(sample_rate, tempo),
                audio.time_ratio(tempo),
            );
            ClipSource::Audio {
                channel,
                offset_frames: offset_frames + skipped.round() as u64,
                audio,
            }
        }
        other => other,
    }
}

impl EngineBridge {
    /// Whether pressing slots does anything: performance mode is on and there
    /// is an engine to play them.
    pub fn can_launch(&self, cx: &Context<Self>) -> bool {
        self.engine.is_some() && self.project.read(cx).project().performance.enabled
    }

    /// Presses a slot or scene. `None` uses the project's launch grid. Starts
    /// playback when stopped. Returns whether the engine got it.
    pub fn launch(
        &mut self,
        target: LaunchTarget,
        quantize: Option<LaunchQuantize>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.can_launch(cx)
            && self.sync_song_and_transport(Stretch::Inline, cx)
            && self.try_send(EngineCommand::Launch { target, quantize })
    }

    /// Lets go of a slot or scene, which ends gate slots.
    pub fn release_launch(&mut self, target: LaunchTarget) {
        self.send(EngineCommand::ReleaseLaunch { target });
    }

    /// Stops one track of the grid, or all of them, on the launch grid.
    pub fn stop_launches(
        &mut self,
        track: Option<PlaylistTrackId>,
        quantize: Option<LaunchQuantize>,
    ) {
        self.send(EngineCommand::StopLaunches { track, quantize });
    }

    /// Whether launches are being recorded into the playlist.
    pub fn recording_launches(&self) -> bool {
        self.launch_capture.is_some()
    }

    /// Starts recording launches, or ends the take and adds its clips to the
    /// playlist as one undo step. Clips land where they were heard, on top of
    /// what is there. Stopping playback ends the take too. Returns the
    /// clips added.
    pub fn record_launches(&mut self, on: bool, cx: &mut Context<Self>) -> Vec<ClipId> {
        if on == self.recording_launches() {
            return Vec::new();
        }
        cx.notify();
        if !on {
            return self.finish_launch_capture(cx);
        }
        let launch = &self.state.launch;
        let mut capture = LaunchCapture {
            from: self.state.playhead,
            carried: launch
                .lanes
                .iter()
                .flatten()
                .filter_map(|lane| Some((lane.track, lane.playing?)))
                .collect(),
            seen: launch.ended_count,
            ..LaunchCapture::default()
        };
        capture.remember_slots(self.project.read(cx).project());
        self.launch_capture = Some(capture);
        Vec::new()
    }

    /// Follows the engine's log. `stopped` says playback just ended.
    pub(super) fn capture_launches(&mut self, stopped: bool, cx: &mut Context<Self>) {
        let Some(capture) = self.launch_capture.as_mut() else {
            return;
        };
        capture.take_ended(&self.state.launch);
        capture.remember_slots(self.project.read(cx).project());
        if stopped {
            self.finish_launch_capture(cx);
        }
    }

    fn finish_launch_capture(&mut self, cx: &mut Context<Self>) -> Vec<ClipId> {
        let Some(mut capture) = self.launch_capture.take() else {
            return Vec::new();
        };
        let playhead = self.state.playhead;
        capture.take_ended(&self.state.launch);
        let playing = self.state.launch.lanes.iter().flatten();
        capture.spans.extend(playing.filter_map(|lane| {
            let playing = lane.playing?;
            Some(LaunchSpan {
                track: lane.track,
                scene: playing.scene,
                start: playing.start,
                end: playhead,
                length: playing.length,
            })
        }));
        let mut clips = capture.clips(self.project.read(cx).project(), self.sample_rate);
        if clips.is_empty() {
            return Vec::new();
        }
        self.project.update(cx, |store, cx| {
            for clip in &mut clips {
                clip.id = store.allocate_clip_id();
            }
            let ids = clips.iter().map(|clip| clip.id).collect();
            let edit = Edit::Batch {
                label: EditLabel(labels::RECORD_LAUNCHES.into()),
                edits: vec![Edit::AddClips { clips }],
            };
            if let Err(error) = store.apply(edit, cx) {
                tracing::warn!(%error, "recorded launches were not added");
                return Vec::new();
            }
            ids
        })
    }
}

/// Arms "Learn MIDI key": the next MIDI key presses this slot from then on.
pub fn start_launch_learn(track: PlaylistTrackId, scene: u8, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| {
        state.launch_learn = Some((track, scene));
        state.set_hint(LAUNCH_LEARN_HINT, cx);
    });
}

/// Gives `key` to the slot that waits for one, taking it from any other slot.
/// Returns whether a slot was waiting.
pub fn learn_launch_key(key: u8, cx: &mut App) -> bool {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let Some((track, scene)) = workspace.update(cx, |state, _| state.launch_learn.take()) else {
        return false;
    };
    let performance = &project.read(cx).project().performance;
    let Some(slot) = performance.slot(track, scene).copied() else {
        // The slot was cleared while it waited.
        return true;
    };
    let others = performance.slots.iter().copied();
    let changed = others
        .filter(|other| other.key == Some(key) && other.cell() != slot.cell())
        .map(|other| LaunchSlot { key: None, ..other })
        .chain([LaunchSlot {
            key: Some(key),
            ..slot
        }]);
    let edit = Edit::Batch {
        label: EditLabel(labels::SET_LAUNCH_SLOT.into()),
        edits: changed
            .map(|slot| Edit::SetLaunchSlot {
                track: slot.track,
                scene: slot.scene,
                slot: Some(slot),
            })
            .collect(),
    };
    match project.update(cx, |store, cx| store.apply(edit, cx)) {
        Ok(()) => workspace.update(cx, |state, cx| state.set_hint(KEY_LEARNED_HINT, cx)),
        Err(error) => tracing::warn!(%error, "could not set the launch key"),
    }
    true
}

/// Presses the slot a MIDI key is assigned to while performance mode is on.
/// Returns the slot, to release when the key goes up.
pub fn press_launch_key(key: u8, cx: &mut App) -> Option<LaunchTarget> {
    let app = AppState::global(cx);
    let engine = app.engine.clone();
    let performance = &app.project.read(cx).project().performance;
    let slot = performance
        .slot_of_key(key)
        .filter(|_| performance.enabled)?;
    let target = LaunchTarget::Slot {
        track: slot.track,
        scene: slot.scene,
    };
    engine.update(cx, |bridge, cx| bridge.launch(target, None, cx));
    Some(target)
}
