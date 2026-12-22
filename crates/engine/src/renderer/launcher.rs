//! Performance mode on the audio thread: one looping clip per playlist
//! track, started and stopped on a grid. Lanes and the log are fixed arrays,
//! so launching never allocates.

use studio_core::audio::{
    LaunchLane, LaunchPlaying, LaunchQueued, LaunchSpan, LaunchState, LaunchTarget,
    RenderLaunchContent, RenderLaunchSlot,
};
use studio_core::{
    LAUNCH_LOG_SLOTS, LaunchMode, LaunchQuantize, MAX_LAUNCH_LANES, PlaylistTrackId, RenderClip,
    RenderClipKind, RenderSong, Tick,
};

use super::scheduler::{ActiveClip, Stage, clip_start, next_in_clip, play_clip, resume_clip};
use super::transport::Transport;

/// The clip a lane loops.
#[derive(Debug, Clone, Copy)]
struct Playing {
    scene: u8,
    /// Tick of the launch.
    start: u64,
    /// Tick where the current pass began.
    pass: u64,
    /// Loop length, at least one tick.
    length: u64,
    kind: RenderClipKind,
    muted: bool,
    /// Next note of a pattern; `None` for audio.
    cursor: Option<ActiveClip>,
}

impl Playing {
    /// The current pass as a clip on the timeline.
    fn clip(&self) -> RenderClip {
        RenderClip {
            start: Tick(self.pass),
            end: Tick(self.pass.saturating_add(self.length)),
            kind: self.kind,
        }
    }
}

/// One playlist track. Free when it neither plays nor waits.
#[derive(Debug, Clone, Copy, Default)]
struct Lane {
    track: PlaylistTrackId,
    playing: Option<Playing>,
    queued: Option<LaunchQueued>,
}

impl Lane {
    fn is_free(&self) -> bool {
        self.playing.is_none() && self.queued.is_none()
    }
}

pub(super) struct Launcher {
    lanes: [Lane; MAX_LAUNCH_LANES],
    ended: [LaunchSpan; LAUNCH_LOG_SLOTS],
    ended_count: u64,
}

/// First tick on the grid that has not been rendered yet.
fn boundary(quantize: LaunchQuantize, transport: &Transport, song: &RenderSong) -> u64 {
    let unit = quantize
        .ticks(song.time_signature)
        .map_or(1, |ticks| ticks.0.max(1));
    let below = (transport.position().max(0.0) as u64) / unit * unit;
    if transport.passed(below) {
        below + unit
    } else {
        below
    }
}

fn same_sound(a: RenderClipKind, b: RenderClipKind) -> bool {
    match (a, b) {
        (
            RenderClipKind::Audio {
                channel,
                offset_frames,
                audio,
            },
            RenderClipKind::Audio {
                channel: other,
                offset_frames: other_offset,
                audio: other_audio,
            },
        ) => {
            channel == other
                && offset_frames == other_offset
                && audio.identity() == other_audio.identity()
        }
        // Notes of a replaced pattern ring out, as they do in the arrangement.
        (RenderClipKind::Pattern { .. }, RenderClipKind::Pattern { .. }) => true,
        _ => false,
    }
}

/// Ends every sound a track started.
fn release_track(track: PlaylistTrackId, stage: &mut Stage<'_>) {
    stage
        .voices
        .release_where(|voice| voice.owner == Some(track));
    stage.processors.release_owner(track, stage.offset);
    stage.rules.arps.release_owner(track);
}

impl Launcher {
    pub(super) fn new() -> Self {
        Self {
            lanes: [Lane::default(); MAX_LAUNCH_LANES],
            ended: [LaunchSpan::default(); LAUNCH_LOG_SLOTS],
            ended_count: 0,
        }
    }

    /// The lane of `track`, or a free one. `None` when all are taken.
    fn lane(&mut self, track: PlaylistTrackId) -> Option<&mut Lane> {
        let index = self
            .lanes
            .iter()
            .position(|lane| lane.track == track && !lane.is_free())
            .or_else(|| self.lanes.iter().position(Lane::is_free))?;
        let lane = &mut self.lanes[index];
        lane.track = track;
        Some(lane)
    }

    /// Presses a slot or scene. Returns whether anything plays or waits.
    pub(super) fn launch(
        &mut self,
        target: LaunchTarget,
        quantize: Option<LaunchQuantize>,
        transport: &Transport,
        song: &RenderSong,
    ) -> bool {
        let quantize = quantize.unwrap_or(song.performance.quantize);
        let at = Tick(boundary(quantize, transport, song));
        match target {
            LaunchTarget::Slot { track, scene } => {
                if let Some(slot) = song.performance.slot(track, scene) {
                    self.press(slot, at, slot.mode == LaunchMode::Toggle);
                }
            }
            LaunchTarget::Scene(scene) => {
                for slot in &song.performance.slots {
                    if slot.scene == scene {
                        self.press(slot, at, false);
                    }
                }
            }
        }
        self.lanes.iter().any(|lane| !lane.is_free())
    }

    fn press(&mut self, slot: &RenderLaunchSlot, at: Tick, toggles: bool) {
        let Some(lane) = self.lane(slot.track) else {
            return;
        };
        let stop = lane.playing.map(|_| LaunchQueued { scene: None, at });
        lane.queued = match slot.content {
            RenderLaunchContent::Stop => stop,
            RenderLaunchContent::Clip { .. } => {
                let queued = lane.queued.map(|queued| queued.scene);
                let playing = lane.playing.is_some_and(|p| p.scene == slot.scene);
                if toggles
                    && (queued == Some(Some(slot.scene)) || (playing && queued == Some(None)))
                {
                    // The second press takes the first one back.
                    None
                } else if toggles && playing {
                    stop
                } else {
                    Some(LaunchQueued {
                        scene: Some(slot.scene),
                        at,
                    })
                }
            }
        };
    }

    /// Lets go of a slot or scene: gate slots stop now.
    pub(super) fn release(
        &mut self,
        target: LaunchTarget,
        transport: &Transport,
        stage: &mut Stage<'_>,
    ) {
        let song = stage.song;
        match target {
            LaunchTarget::Slot { track, scene } => {
                if let Some(slot) = song.performance.slot(track, scene) {
                    self.let_go(slot, transport, stage);
                }
            }
            LaunchTarget::Scene(scene) => {
                for slot in &song.performance.slots {
                    if slot.scene == scene {
                        self.let_go(slot, transport, stage);
                    }
                }
            }
        }
    }

    fn let_go(&mut self, slot: &RenderLaunchSlot, transport: &Transport, stage: &mut Stage<'_>) {
        let index = self
            .lanes
            .iter()
            .position(|lane| lane.track == slot.track && !lane.is_free());
        let Some(index) = index.filter(|_| slot.mode == LaunchMode::Gate) else {
            return;
        };
        let lane = &mut self.lanes[index];
        if lane.queued.is_some_and(|q| q.scene == Some(slot.scene)) {
            lane.queued = None;
        }
        if lane.playing.is_some_and(|p| p.scene == slot.scene) {
            let now = boundary(LaunchQuantize::Off, transport, stage.song);
            self.end(index, now);
            release_track(slot.track, stage);
        }
    }

    /// Queues a stop on one track, or on all.
    pub(super) fn stop(
        &mut self,
        track: Option<PlaylistTrackId>,
        quantize: Option<LaunchQuantize>,
        transport: &Transport,
        song: &RenderSong,
    ) {
        let quantize = quantize.unwrap_or(song.performance.quantize);
        let at = Tick(boundary(quantize, transport, song));
        for lane in &mut self.lanes {
            if track.is_none_or(|track| track == lane.track) {
                lane.queued = lane.playing.map(|_| LaunchQueued { scene: None, at });
            }
        }
    }

    /// Ends the playing clip of a lane and logs it.
    fn end(&mut self, index: usize, at: u64) {
        let lane = &mut self.lanes[index];
        if let Some(playing) = lane.playing.take()
            && at > playing.start
        {
            self.ended[(self.ended_count % LAUNCH_LOG_SLOTS as u64) as usize] = LaunchSpan {
                track: lane.track,
                scene: playing.scene,
                start: Tick(playing.start),
                end: Tick(at),
                length: Tick(playing.length),
            };
            self.ended_count += 1;
        }
    }

    /// Ends everything at the playhead. The caller releases the sounds.
    pub(super) fn end_all(&mut self, transport: &Transport, song: &RenderSong) {
        let now = boundary(LaunchQuantize::Off, transport, song);
        for index in 0..self.lanes.len() {
            self.end(index, now);
            self.lanes[index].queued = None;
        }
    }

    /// Follows a new song and points every cursor at its next note. Audio
    /// that should sound and does not starts partway through.
    pub(super) fn seek(&mut self, transport: &Transport, stage: &mut Stage<'_>) {
        let song = stage.song;
        for index in 0..self.lanes.len() {
            let track = self.lanes[index].track;
            let Some(mut playing) = self.lanes[index].playing else {
                continue;
            };
            let slot = song.performance.slot(track, playing.scene);
            let Some((kind, length, muted)) = slot.and_then(|slot| match slot.content {
                RenderLaunchContent::Clip { kind, length } => {
                    Some((kind, length.0.max(1), slot.muted))
                }
                RenderLaunchContent::Stop => None,
            }) else {
                self.end(index, boundary(LaunchQuantize::Off, transport, song));
                release_track(track, stage);
                continue;
            };
            let resized = length != playing.length;
            if resized || (muted && !playing.muted) || !same_sound(kind, playing.kind) {
                // Audio voices know their old length and settings.
                stage.voices.release_clips_of(track);
            }
            if resized {
                let elapsed = (transport.position().max(0.0) as u64).saturating_sub(playing.pass);
                playing.pass += elapsed / length * length;
            }
            playing.kind = kind;
            playing.length = length;
            playing.muted = muted;
            playing.cursor = None;
            let clip = playing.clip();
            if !muted {
                playing.cursor = resume_clip(&clip, 0, Some(track), transport, stage);
            }
            self.lanes[index].playing = Some(playing);
        }
    }

    /// Starts, stops and loops what is due, then plays the notes due now.
    pub(super) fn dispatch(&mut self, transport: &Transport, stage: &mut Stage<'_>) {
        let song = stage.song;
        for index in 0..self.lanes.len() {
            let track = self.lanes[index].track;
            if let Some(queued) = self.lanes[index].queued
                && transport.due(queued.at.0)
            {
                self.lanes[index].queued = None;
                if self.lanes[index].playing.is_some() {
                    self.end(index, queued.at.0);
                    release_track(track, stage);
                }
                let slot = queued
                    .scene
                    .and_then(|scene| song.performance.slot(track, scene));
                if let Some(slot) = slot
                    && let RenderLaunchContent::Clip { kind, length } = slot.content
                {
                    let playing = Playing {
                        scene: slot.scene,
                        start: queued.at.0,
                        pass: queued.at.0,
                        length: length.0.max(1),
                        kind,
                        muted: slot.muted,
                        cursor: None,
                    };
                    self.lanes[index].playing = Some(playing);
                    self.begin_pass(index, transport, stage);
                }
            }
            while let Some(playing) = &mut self.lanes[index].playing
                && transport.due(playing.pass.saturating_add(playing.length))
            {
                playing.pass += playing.length;
                self.begin_pass(index, transport, stage);
            }
            if let Some(playing) = &mut self.lanes[index].playing
                && let Some(at) = playing.cursor
            {
                playing.cursor = play_clip(&playing.clip(), at, Some(track), transport, stage);
            }
        }
    }

    /// Points a lane at the first note of its pass, or starts its audio.
    fn begin_pass(&mut self, index: usize, transport: &Transport, stage: &mut Stage<'_>) {
        let lane = &mut self.lanes[index];
        if let Some(playing) = &mut lane.playing {
            playing.cursor = None;
            if !playing.muted {
                let clip = playing.clip();
                playing.cursor = match clip.kind {
                    RenderClipKind::Pattern { .. } => clip_start(&clip, 0, stage.song),
                    RenderClipKind::Audio { .. } => {
                        resume_clip(&clip, 0, Some(lane.track), transport, stage)
                    }
                };
            }
        }
    }

    /// Hands every tick where something happens next to `consider`.
    pub(super) fn events(&self, song: &RenderSong, mut consider: impl FnMut(u64)) {
        for lane in &self.lanes {
            if let Some(queued) = lane.queued {
                consider(queued.at.0);
            }
            if let Some(playing) = &lane.playing {
                let clip = playing.clip();
                consider(clip.end.0);
                if let Some(tick) = playing.cursor.and_then(|at| next_in_clip(&clip, at, song)) {
                    consider(tick);
                }
            }
        }
    }

    /// Writes every field of the published state.
    pub(super) fn publish(&self, state: &mut LaunchState) {
        for (out, lane) in state.lanes.iter_mut().zip(&self.lanes) {
            *out = (!lane.is_free()).then(|| LaunchLane {
                track: lane.track,
                playing: lane.playing.map(|playing| LaunchPlaying {
                    scene: playing.scene,
                    start: Tick(playing.start),
                    pass: Tick(playing.pass),
                    length: Tick(playing.length),
                }),
                queued: lane.queued,
            });
        }
        state.ended = self.ended;
        state.ended_count = self.ended_count;
    }
}
