//! Finds the notes and clips that fall due and starts their voices.

use std::sync::Arc;

use studio_core::time::ticks_per_signature_beat;
use studio_core::{
    PlayMode, PlaylistTrackId, RenderClip, RenderClipKind, RenderMarkerAction, RenderNote,
    RenderPattern, RenderSong, STRETCH_UNITY_PPM, Tick, clip_gain,
};

use super::launcher::Launcher;
use super::renderer::trash::Trash;
use super::transport::Transport;
use crate::config::{EMPTY_PATTERN_TICKS, FRAME_EPSILON, MAX_ACTIVE_CLIPS};
use crate::metronome::click::Metronome;
use crate::processors::rack::ProcessorRack;
use crate::voice::pool::VoicePool;
use crate::voice::rules::{NotePlay, Players, VoiceRules};
use crate::voice::sampler::{ClipEnvelope, VoiceOrigin, VoiceStart};

/// A pattern clip under the playhead.
#[derive(Debug, Clone, Copy)]
pub(super) struct ActiveClip {
    /// Index in the song; unused for launched clips.
    clip: usize,
    /// Which repeat of the pattern inside the clip.
    pass: u64,
    /// Next note of the pattern.
    note: usize,
}

/// What the scheduler drives.
pub(crate) struct Stage<'a> {
    pub(crate) song: &'a RenderSong,
    pub(crate) voices: &'a mut VoicePool,
    pub(crate) metronome: &'a mut Metronome,
    pub(crate) trash: &'a mut Trash,
    pub(crate) processors: &'a mut ProcessorRack,
    pub(crate) rules: &'a mut VoiceRules,
    pub(crate) sample_rate: u32,
    /// Frame inside the block where the current segment starts.
    pub(crate) offset: usize,
}

impl Stage<'_> {
    /// What starting a note drives.
    pub(crate) fn players(&mut self) -> Players<'_> {
        Players {
            song: self.song,
            voices: self.voices,
            processors: self.processors,
            trash: self.trash,
            rules: self.rules,
            sample_rate: self.sample_rate,
        }
    }
}

/// Cursors into the song. Rebuilt by `seek` after any jump or song change.
pub(crate) struct Scheduler {
    /// Next note in pattern mode.
    note: usize,
    /// Next clip to activate in song mode.
    clip: usize,
    active: Vec<ActiveClip>,
    beat: u64,
    /// Launched clips. They play instead of the above in performance mode.
    pub(super) launcher: Launcher,
    /// Next time marker with an action in song mode.
    marker: usize,
}

/// Length of a metronome beat: the time signature's beat unit.
pub(crate) fn beat_ticks(song: &RenderSong) -> u64 {
    ticks_per_signature_beat(song.time_signature).0
}

/// Loop length of a pattern, never zero.
fn loop_length(pattern: Option<&RenderPattern>) -> u64 {
    match pattern {
        Some(pattern) if pattern.length.0 > 0 => pattern.length.0,
        _ => EMPTY_PATTERN_TICKS,
    }
}

/// The tick to report. A block that ends exactly on the loop point has not
/// wrapped yet, but the playhead is already back at the start.
pub(crate) fn playhead(transport: &Transport, song: &RenderSong) -> Tick {
    let tick = transport.tick();
    match transport.mode {
        _ if song.performance.enabled => tick,
        PlayMode::Pattern => {
            Tick(tick.0 % loop_length(song.patterns.get(transport.pattern as usize)))
        }
        PlayMode::Song => tick,
    }
}

/// The position processors follow, in ticks. It keeps the fraction of a tick
/// the playhead drops: an effect that reads its place in the song from a
/// rounded position jumps by up to a tick at every block.
pub(crate) fn exact_playhead(transport: &Transport, song: &RenderSong) -> f64 {
    // The whole tick wins when the position sits a rounding error below it.
    let fraction = (transport.position() - transport.tick().0 as f64).max(0.0);
    playhead(transport, song).0 as f64 + fraction
}

/// Song position of note `index` in a pass of a clip, if it still falls inside.
fn clip_note<'a>(
    clip: &RenderClip,
    pattern: &'a RenderPattern,
    offset: Tick,
    at: ActiveClip,
) -> Option<(u64, &'a RenderNote)> {
    let length = loop_length(Some(pattern));
    let note = pattern.notes.get(at.note).filter(|n| n.start.0 < length)?;
    let inner = at.pass.saturating_mul(length).saturating_add(note.start.0);
    let tick = clip.start.0.saturating_add(inner.checked_sub(offset.0)?);
    (tick < clip.end.0).then_some((tick, note))
}

/// The pattern a clip plays and its offset, if it is a pattern clip.
fn clip_pattern<'a>(clip: &RenderClip, song: &'a RenderSong) -> Option<(&'a RenderPattern, Tick)> {
    let RenderClipKind::Pattern { pattern, offset } = clip.kind else {
        return None;
    };
    Some((song.patterns.get(pattern as usize)?, offset))
}

/// Points at the first note of a pattern clip.
pub(super) fn clip_start(clip: &RenderClip, index: usize, song: &RenderSong) -> Option<ActiveClip> {
    let (pattern, offset) = clip_pattern(clip, song)?;
    let length = loop_length(Some(pattern));
    let inner = offset.0 % length;
    Some(ActiveClip {
        clip: index,
        pass: offset.0 / length,
        note: pattern.notes.partition_point(|note| note.start.0 < inner),
    })
}

/// Points at the first note of a pattern clip that has not played yet. An
/// audio clip starts partway through instead, when playing.
pub(super) fn resume_clip(
    clip: &RenderClip,
    index: usize,
    owner: Option<PlaylistTrackId>,
    transport: &Transport,
    stage: &mut Stage<'_>,
) -> Option<ActiveClip> {
    if transport.playing && matches!(clip.kind, RenderClipKind::Audio { .. }) {
        start_audio_clip(clip, owner, transport, stage);
    }
    let (pattern, offset) = clip_pattern(clip, stage.song)?;
    let length = loop_length(Some(pattern));
    let now = (transport.position().max(0.0) as u64).saturating_sub(clip.start.0);
    let pass = offset.0.saturating_add(now) / length;
    let note = pattern.notes.partition_point(|note| {
        let song_tick = (pass * length + note.start.0 + clip.start.0).checked_sub(offset.0);
        song_tick.is_none_or(|tick| transport.passed(tick))
    });
    Some(ActiveClip {
        clip: index,
        pass,
        note,
    })
}

/// Plays the notes of a pattern clip due now. Returns where it is after them,
/// or `None` once the clip is over.
pub(super) fn play_clip(
    clip: &RenderClip,
    mut at: ActiveClip,
    owner: Option<PlaylistTrackId>,
    transport: &Transport,
    stage: &mut Stage<'_>,
) -> Option<ActiveClip> {
    let (pattern, offset) = clip_pattern(clip, stage.song)?;
    let length = loop_length(Some(pattern));
    loop {
        if transport.due(clip.end.0) {
            return None;
        }
        match clip_note(clip, pattern, offset, at) {
            Some((tick, note)) => {
                if !transport.due(tick) {
                    return Some(at);
                }
                let end = tick.saturating_add(note.length.0).min(clip.end.0);
                start_note(note, transport.frames_between(tick, end), owner, stage);
                at.note += 1;
            }
            // This pass is done. Move on if the next one starts inside the clip.
            None => {
                let next_pass = (at.pass + 1).saturating_mul(length);
                let start = clip.start.0 + next_pass.saturating_sub(offset.0);
                if start >= clip.end.0 || !transport.due(start) {
                    return Some(at);
                }
                at.pass += 1;
                at.note = 0;
            }
        }
    }
}

/// Song position of the next note of a pattern clip, of its next pass, or of
/// its end.
pub(super) fn next_in_clip(clip: &RenderClip, at: ActiveClip, song: &RenderSong) -> Option<u64> {
    let (pattern, offset) = clip_pattern(clip, song)?;
    Some(match clip_note(clip, pattern, offset, at) {
        Some((tick, _)) => tick,
        None => {
            let next_pass = (at.pass + 1).saturating_mul(loop_length(Some(pattern)));
            let start = clip.start.0 + next_pass.saturating_sub(offset.0);
            start.min(clip.end.0)
        }
    })
}

impl Scheduler {
    pub(crate) fn new() -> Self {
        Self {
            note: 0,
            clip: 0,
            active: Vec::with_capacity(MAX_ACTIVE_CLIPS),
            beat: 0,
            launcher: Launcher::new(),
            marker: 0,
        }
    }

    /// The action of the marker song playback has reached, once each pass.
    pub(crate) fn take_marker(
        &mut self,
        transport: &Transport,
        song: &RenderSong,
    ) -> Option<RenderMarkerAction> {
        if transport.mode != PlayMode::Song || transport.recording {
            return None;
        }
        let marker = song.markers.get(self.marker)?;
        if !transport.due(marker.at.0) {
            return None;
        }
        self.marker += 1;
        Some(marker.action)
    }

    /// Points every cursor at the first event that has not played yet. When
    /// playing, audio clips under the playhead start partway through.
    pub(crate) fn seek(&mut self, transport: &mut Transport, stage: &mut Stage<'_>) {
        self.active.clear();
        let beat = beat_ticks(stage.song);
        match transport.mode {
            _ if stage.song.performance.enabled => self.launcher.seek(transport, stage),
            PlayMode::Pattern => {
                let pattern = stage.song.patterns.get(transport.pattern as usize);
                let length = loop_length(pattern);
                // A shorter pattern can leave the playhead past its end.
                while transport.position() >= length as f64 + FRAME_EPSILON {
                    let beyond = transport.position() % length as f64;
                    transport.seek(beyond);
                }
                self.note = pattern.map_or(0, |pattern| {
                    pattern
                        .notes
                        .partition_point(|note| transport.passed(note.start.0))
                });
            }
            PlayMode::Song => self.seek_song(transport, stage),
        }
        self.beat = (transport.position().max(0.0) as u64) / beat;
        while transport.passed(self.beat * beat) {
            self.beat += 1;
        }
    }

    fn seek_song(&mut self, transport: &Transport, stage: &mut Stage<'_>) {
        let song = stage.song;
        // A marker under the playhead stays quiet: starting or landing on it
        // must not pause or skip at once.
        self.marker = song
            .markers
            .partition_point(|marker| transport.due(marker.at.0));
        self.clip = song
            .clips
            .partition_point(|clip| transport.passed(clip.start.0));
        for (index, clip) in song.clips[..self.clip].iter().enumerate() {
            if transport.due(clip.end.0) {
                continue;
            }
            if let Some(at) = resume_clip(clip, index, None, transport, stage) {
                self.activate(at);
            }
        }
    }

    fn activate(&mut self, clip: ActiveClip) {
        // Beyond the limit a clip is skipped: growing would allocate.
        if self.active.len() < MAX_ACTIVE_CLIPS {
            self.active.push(clip);
        }
    }

    /// Plays everything due at the current frame. Returns false once the song
    /// has ended.
    pub(crate) fn dispatch(&mut self, transport: &mut Transport, stage: &mut Stage<'_>) -> bool {
        match transport.mode {
            _ if stage.song.performance.enabled => self.launcher.dispatch(transport, stage),
            PlayMode::Pattern => self.dispatch_pattern(transport, stage),
            PlayMode::Song => {
                if !transport.recording
                    && stage.song.loop_region.is_none()
                    && transport.due(stage.song.song_length.0)
                {
                    return false;
                }
                self.dispatch_song(transport, stage);
            }
        }
        let beat = beat_ticks(stage.song);
        let beats = u64::from(stage.song.time_signature.numerator.max(1));
        while transport.due(self.beat * beat) {
            stage.metronome.trigger(self.beat.is_multiple_of(beats));
            self.beat += 1;
        }
        true
    }

    fn dispatch_pattern(&mut self, transport: &mut Transport, stage: &mut Stage<'_>) {
        let song = stage.song;
        let pattern = song.patterns.get(transport.pattern as usize);
        let length = loop_length(pattern);
        if transport.due(length) {
            transport.wrap(Tick(length));
            self.note = 0;
            self.beat = 0;
        }
        let Some(pattern) = pattern else {
            return;
        };
        while let Some(note) = pattern.notes.get(self.note) {
            if note.start.0 >= length || !transport.due(note.start.0) {
                break;
            }
            let end = note.start.0.saturating_add(note.length.0);
            start_note(
                note,
                transport.frames_between(note.start.0, end),
                None,
                stage,
            );
            self.note += 1;
        }
    }

    fn dispatch_song(&mut self, transport: &Transport, stage: &mut Stage<'_>) {
        let song = stage.song;
        while let Some(clip) = song.clips.get(self.clip) {
            if !transport.due(clip.start.0) {
                break;
            }
            match clip.kind {
                RenderClipKind::Pattern { .. } => {
                    if let Some(at) = clip_start(clip, self.clip, song) {
                        self.activate(at);
                    }
                }
                RenderClipKind::Audio { .. } => start_audio_clip(clip, None, transport, stage),
            }
            self.clip += 1;
        }
        self.active.retain_mut(|at| {
            let next = song
                .clips
                .get(at.clip)
                .and_then(|clip| play_clip(clip, *at, None, transport, stage));
            next.map(|next| *at = next).is_some()
        });
    }

    /// Frames until the next event after a `dispatch`, at least one.
    pub(crate) fn next_event_in(&self, transport: &Transport, song: &RenderSong) -> usize {
        let mut next = transport.frames_until(self.beat * beat_ticks(song));
        let mut consider = |tick: u64| next = next.min(transport.frames_until(tick));
        match transport.mode {
            _ if song.performance.enabled => self.launcher.events(song, consider),
            PlayMode::Pattern => {
                let pattern = song.patterns.get(transport.pattern as usize);
                let length = loop_length(pattern);
                consider(length);
                if let Some(note) = pattern.and_then(|p| p.notes.get(self.note))
                    && note.start.0 < length
                {
                    consider(note.start.0);
                }
            }
            PlayMode::Song => {
                if !transport.recording {
                    match song.loop_region {
                        Some(region) => consider(region.end.0),
                        None => consider(song.song_length.0),
                    }
                }
                if let Some(clip) = song.clips.get(self.clip) {
                    consider(clip.start.0);
                }
                if !transport.recording
                    && let Some(marker) = song.markers.get(self.marker)
                {
                    consider(marker.at.0);
                }
                for at in &self.active {
                    let clip = song.clips.get(at.clip);
                    if let Some(tick) = clip.and_then(|clip| next_in_clip(clip, *at, song)) {
                        consider(tick);
                    }
                }
            }
        }
        next.max(1) as usize
    }
}

fn start_note(
    note: &RenderNote,
    frames: u64,
    owner: Option<PlaylistTrackId>,
    stage: &mut Stage<'_>,
) {
    let offset = stage.offset;
    let curve = note
        .curve
        .and_then(|index| stage.song.curves.get(index as usize))
        .map(|curve| curve.key);
    stage.players().schedule(NotePlay {
        channel: note.channel,
        key: note.key,
        velocity: note.velocity,
        release: note.release,
        pan: note.pan,
        length: Some(frames),
        offset,
        glide: note.glide,
        owner,
        fine_pitch: note.fine_pitch,
        curve,
    });
}

/// Starts the voice of an audio clip at the playhead, unless it already plays.
fn start_audio_clip(
    clip: &RenderClip,
    owner: Option<PlaylistTrackId>,
    transport: &Transport,
    stage: &mut Stage<'_>,
) {
    let RenderClipKind::Audio {
        channel: index,
        offset_frames,
        audio,
    } = clip.kind
    else {
        return;
    };
    let Some(channel) = stage.song.channels.get(index as usize) else {
        return;
    };
    let buffer = match audio.buffer {
        Some(prepared) => stage.song.clip_buffers.get(prepared as usize),
        None => channel.sample.as_ref(),
    };
    let Some(buffer) = buffer else {
        return;
    };
    let origin = VoiceOrigin::Clip {
        start: clip.start.0,
        offset_frames,
        audio: audio.identity(),
    };
    if stage.voices.plays_clip(index, origin, owner) {
        return;
    }
    let remaining = transport.frames_until(clip.end.0);
    if remaining <= 0 {
        return;
    }
    let frames_per_tick = transport.frames_per_tick();
    let speed = f64::from(audio.speed_ppm) / f64::from(STRETCH_UNITY_PPM);
    let step = speed * f64::from(buffer.sample_rate) / f64::from(stage.sample_rate);
    let buffer_ratio = f64::from(audio.buffer_ppm) / f64::from(STRETCH_UNITY_PPM);
    let elapsed = (transport.position() - clip.start.0 as f64).max(0.0);
    let elapsed_frames = (elapsed * frames_per_tick).round();
    let envelope = ClipEnvelope {
        played: elapsed_frames,
        length: elapsed_frames + remaining as f64,
        fade_in: audio.fades.fade_in.0 as f64 * frames_per_tick,
        fade_out: audio.fades.fade_out.0 as f64 * frames_per_tick,
        fade_in_curve: audio.fades.fade_in_curve,
        fade_out_curve: audio.fades.fade_out_curve,
        gain: clip_gain(audio.gain_millibels),
    };
    let Some(slot) = stage.voices.reserve(stage.trash) else {
        return;
    };
    stage.voices.start(
        slot,
        VoiceStart {
            buffer: Arc::clone(buffer),
            origin,
            owner,
            channel: index,
            key: channel.root_key,
            position: offset_frames as f64 * buffer_ratio + elapsed_frames * step,
            step,
            velocity: 1.0,
            note_pan: 0.0,
            release_in: Some(remaining as u64),
            glide: None,
            envelope: Some(envelope),
        },
        channel,
    );
}
