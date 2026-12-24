//! Resampling, FL Studio's "render to audio": bounces a stretch of the
//! song, a mixer track or a channel to a file, and may put it in the
//! playlist beside or instead of what it was made from.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{
    ChannelId, ChannelKind, Clip, ClipId, ClipSource, Edit, EditError, MixerTrackIndex, PatternId,
    PlaylistTrackId, Project, Tick, split_clip, unique_name,
};
use studio_engine::RenderRange;

use super::isolate::isolate_track;
use super::render::{free_render_path, neutral_master, resolve_range, seconds};
use super::types::{Bounce, Consolidation, Rendered, Resample};
use crate::apply::{Applied, AudioProbes, apply_batch, merge_undo, sample_rate_of};
use crate::command::Command;
use crate::config::{CONSOLIDATE_MASTER_GAIN, RESAMPLE_FILE_STEM, RESAMPLE_LABEL};
use crate::error::{ControlError, Invalid};
use crate::query::song_length;
use crate::session::{ResampleModeSpec, ResampleSourceSpec, ResampleSpec};
use crate::view::Response;

/// Works out a resample into a new file in `dir`: the stretch, a project
/// copy that plays only the source through a neutral master, and where the
/// audio goes. Renders and writes nothing.
///
/// A mixer track renders as if soloed, so tracks that feed it are heard. A
/// channel renders only its own notes and clips, through its mixer track.
pub fn plan_resample(
    project: &Project,
    spec: &ResampleSpec,
    dir: &Path,
) -> Result<Resample, ControlError> {
    if !dir.is_absolute() {
        return Err(Invalid::Folder(dir.to_path_buf()).into());
    }
    let range = match resolve_range(project, spec.range)? {
        Some(range) => range,
        None => RenderRange {
            start: Tick::ZERO,
            end: song_length(project),
        },
    };
    if range.end <= range.start {
        return Err(Invalid::EmptyRange {
            start: range.start.0,
            end: range.end.0,
        }
        .into());
    }
    let mut copy = source_copy(project, spec.source)?;
    // An audio clip's voice takes off what this gain adds, as in a
    // consolidate. A file on its own keeps the level of the mix.
    let gain = match spec.mode {
        ResampleModeSpec::File => 1.0,
        ResampleModeSpec::Place | ResampleModeSpec::Replace => CONSOLIDATE_MASTER_GAIN,
    };
    neutral_master(&mut copy, gain);
    if let Some(track) = spec.track {
        project
            .track(track)
            .ok_or(EditError::TrackNotFound(track))?;
    }
    let stem = spec.name.as_deref().unwrap_or(RESAMPLE_FILE_STEM);
    let resample = Resample {
        render: Consolidation {
            project: copy,
            range,
            path: free_render_path(project, dir, stem)?,
            // Unused until the audio is placed, which picks a track again.
            track: spec.track.unwrap_or(PlaylistTrackId(0)),
            clips: Vec::new(),
            label: RESAMPLE_LABEL,
        },
        mode: spec.mode,
        source: spec.source,
        track: spec.track,
    };
    // A dry run, so nothing renders when the audio has nowhere to go.
    if spec.mode != ResampleModeSpec::File {
        let mut trial = project.clone();
        resample.make_room(&mut trial)?;
    }
    Ok(resample)
}

/// `project` with only `source` sounding.
fn source_copy(project: &Project, source: ResampleSourceSpec) -> Result<Project, ControlError> {
    Ok(match source {
        ResampleSourceSpec::Song => project.clone(),
        ResampleSourceSpec::MixerTrack { track } => {
            check_insert(project, track)?;
            isolate_track(project, track)
        }
        ResampleSourceSpec::Channel { channel } => {
            let found = project
                .channel(channel)
                .ok_or(EditError::ChannelNotFound(channel))?;
            let mut heard = vec![channel];
            if let ChannelKind::Layer { children } = &found.kind {
                heard.extend(children);
            }
            let mut copy = project.clone();
            for pattern in &mut copy.patterns {
                pattern.lanes.retain(|lane| lane.channel == channel);
            }
            copy.playlist.clips.retain(|clip| {
                !matches!(clip.source, ClipSource::Audio { channel: other, .. } if other != channel)
            });
            for player in &mut copy.channels {
                if heard.contains(&player.id) {
                    player.muted = false;
                }
            }
            copy
        }
    })
}

fn check_insert(project: &Project, track: MixerTrackIndex) -> Result<(), ControlError> {
    if track == MixerTrackIndex::MASTER {
        return Err(Invalid::ResampleMaster.into());
    }
    if project.mixer_track(track).is_none() {
        return Err(EditError::MixerTrackOutOfRange(track).into());
    }
    Ok(())
}

/// Edits that silence the source over a stretch.
struct Removal {
    edits: Vec<Edit>,
    /// Clips cut, deleted or pointed at a pattern without the source.
    clips: Vec<ClipId>,
    /// Track of the earliest one.
    track: PlaylistTrackId,
}

impl Resample {
    /// Silences the source when it is replaced, and finds the track the
    /// audio goes on. On an error only the id counter changes.
    fn make_room(
        &self,
        project: &mut Project,
    ) -> Result<(PlaylistTrackId, Vec<ClipId>, Option<Applied>), ControlError> {
        let range = self.render.range;
        let (wished, clips, cleared) = match self.mode {
            ResampleModeSpec::Replace => {
                let removal = remove_source(project, self.source, range)?;
                let cleared = crate::apply::apply_edits(
                    project,
                    RESAMPLE_LABEL,
                    removal.edits,
                    Response::Done,
                )?;
                (Some(removal.track), removal.clips, Some(cleared))
            }
            ResampleModeSpec::Place | ResampleModeSpec::File => (None, Vec::new(), None),
        };
        let track = match self.track {
            Some(track) => Some(track),
            None => wished
                .filter(|track| is_free(project, *track, range))
                .or_else(|| {
                    project
                        .playlist
                        .tracks
                        .iter()
                        .find(|track| !track.muted && is_free(project, track.id, range))
                        .map(|track| track.id)
                }),
        };
        match (track, cleared) {
            (Some(track), cleared) => Ok((track, clips, cleared)),
            (None, cleared) => {
                undo(project, cleared)?;
                Err(Invalid::NoFreeTrack.into())
            }
        }
    }
}

impl Bounce for Resample {
    fn song(&self) -> &Consolidation {
        &self.render
    }

    fn apply(&self, project: &mut Project, rendered: Rendered) -> Result<Applied, ControlError> {
        let range = self.render.range;
        let mut response = Response::Resampled {
            path: self.render.path.clone(),
            start: range.start,
            seconds: seconds(rendered.frames, rendered.sample_rate),
            sample_rate: rendered.sample_rate,
            peak: rendered.peak,
            clip: None,
            channel: None,
            track: None,
            replaced: Vec::new(),
        };
        if self.mode == ResampleModeSpec::File {
            return Ok(Applied {
                response,
                undo: None,
            });
        }
        let ids = project.id_counter();
        // Sources may have changed while the audio rendered, so what to
        // silence is worked out from the project as it is now.
        let (on, clips, cleared) = self.make_room(project).inspect_err(|_| {
            project.restore_id_counter(ids);
        })?;
        let place = Command::PlaceAudioClip {
            track: on,
            sample: self.render.path.clone(),
            start: range.start,
            length: None,
            mixer_track: None,
        };
        let placed = match apply_batch(project, Some(RESAMPLE_LABEL.to_owned()), vec![place]) {
            Ok(placed) => placed,
            Err(error) => {
                undo(project, cleared)?;
                project.restore_id_counter(ids);
                return Err(error);
            }
        };
        if let Response::Resampled {
            clip,
            channel,
            track,
            replaced,
            ..
        } = &mut response
            && let Some((new, plays, _)) = placed.response.placed_clip()
        {
            (*clip, *channel, *track) = (Some(new), Some(plays), Some(on));
            *replaced = clips;
        }
        Ok(Applied {
            response,
            undo: merge_undo(cleared.and_then(|cleared| cleared.undo), placed.undo),
        })
    }
}

fn undo(project: &mut Project, applied: Option<Applied>) -> Result<(), EditError> {
    if let Some(step) = applied.and_then(|applied| applied.undo) {
        studio_core::apply(project, step.inverse)?;
    }
    Ok(())
}

/// Whether no clip on `track` touches `range`.
fn is_free(project: &Project, track: PlaylistTrackId, range: RenderRange) -> bool {
    !project
        .playlist
        .clips
        .iter()
        .any(|clip| clip.track == track && overlaps(clip, range))
}

fn overlaps(clip: &Clip, range: RenderRange) -> bool {
    clip.start < range.end && clip.start.saturating_add(clip.length) > range.start
}

/// Whose notes and clips a source renders, or `None` for everybody's.
fn sources(
    project: &Project,
    source: ResampleSourceSpec,
) -> Result<Option<BTreeSet<ChannelId>>, ControlError> {
    let track = match source {
        ResampleSourceSpec::Song => return Ok(None),
        ResampleSourceSpec::Channel { channel } => return Ok(Some([channel].into())),
        ResampleSourceSpec::MixerTrack { track } => track,
    };
    let feeders = feeders(project, track);
    let feeds = |id: &ChannelId| {
        project
            .channel(*id)
            .is_some_and(|channel| feeders.contains(&channel.mixer_track))
    };
    let mut found = BTreeSet::new();
    for channel in &project.channels {
        let inside = match &channel.kind {
            ChannelKind::Layer { children } => {
                let children: Vec<&ChannelId> = children
                    .iter()
                    .filter(|child| project.channel(**child).is_some())
                    .collect();
                let inside = children.iter().filter(|child| feeds(child)).count();
                if inside > 0 && inside < children.len() {
                    return Err(Invalid::PartialLayer(channel.id.0, track.0).into());
                }
                inside > 0
            }
            _ => feeds(&channel.id),
        };
        if inside && !channel.muted {
            found.insert(channel.id);
        }
    }
    Ok(Some(found))
}

/// `track` and every mixer track whose sound reaches it.
fn feeders(project: &Project, track: MixerTrackIndex) -> BTreeSet<MixerTrackIndex> {
    let mut found = BTreeSet::from([track]);
    loop {
        let before = found.len();
        for (index, strip) in project.mixer.tracks.iter().enumerate().skip(1) {
            let sends = strip.sends.iter().filter(|send| !send.sidechain);
            let mut targets = std::iter::once(strip.route_to).chain(sends.map(|send| send.to));
            if targets.any(|target| found.contains(&target)) {
                found.insert(MixerTrackIndex(index as u16));
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// Works out how to silence `source` over `range`. Clips that reach past
/// the range are cut at its edges. Audio clips of the source, and pattern
/// clips that play nothing else, are deleted; a pattern that also plays
/// other channels is swapped for a copy without the source. Automation
/// clips and clips that make no sound stay.
fn remove_source(
    project: &mut Project,
    source: ResampleSourceSpec,
    range: RenderRange,
) -> Result<Removal, ControlError> {
    let sources = sources(project, source)?;
    let played = |channel: ChannelId| sources.as_ref().is_none_or(|set| set.contains(&channel));
    // The whole song leaves the audio of muted channels alone: it was not in
    // the render.
    let silent: BTreeSet<ChannelId> = match source {
        ResampleSourceSpec::Song => project
            .channels
            .iter()
            .filter(|channel| channel.muted)
            .map(|channel| channel.id)
            .collect(),
        _ => BTreeSet::new(),
    };
    let audible: Vec<Clip> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| !clip.muted && overlaps(clip, range))
        .filter(|clip| project.track(clip.track).is_some_and(|track| !track.muted))
        .copied()
        .collect();
    let mut copies: HashMap<PatternId, PatternId> = HashMap::new();
    let mut edits = Vec::new();
    let (mut removed, mut replaced, mut added) = (Vec::new(), Vec::new(), Vec::new());
    let mut touched = Vec::new();
    for clip in audible {
        let kept_source = match clip.source {
            ClipSource::Automation { .. } => continue,
            ClipSource::Audio { channel, .. } if played(channel) && !silent.contains(&channel) => {
                None
            }
            ClipSource::Audio { .. } => continue,
            ClipSource::Pattern { pattern, offset } => {
                let lanes = project.pattern(pattern).map_or(&[][..], |p| &p.lanes);
                let mut sounding = lanes.iter().filter(|lane| !lane.notes.is_empty());
                if !sounding.clone().any(|lane| played(lane.channel)) {
                    continue;
                }
                if sounding.all(|lane| played(lane.channel)) {
                    None
                } else {
                    let copy = match copies.get(&pattern) {
                        Some(copy) => *copy,
                        None => {
                            let edit = pattern_without(project, pattern, copies.len(), &played)?;
                            let copy = edit.pattern.id;
                            edits.push(Edit::AddPattern {
                                pattern: edit.pattern,
                                index: edit.index,
                            });
                            copies.insert(pattern, copy);
                            copy
                        }
                    };
                    Some(ClipSource::Pattern {
                        pattern: copy,
                        offset,
                    })
                }
            }
        };
        touched.push(clip);
        let mut pieces = cut_around(project, clip, range, kept_source)?.into_iter();
        match pieces.next() {
            // The first piece keeps the clip's id.
            Some(first) => replaced.push(first),
            None => removed.push(clip.id),
        }
        for mut piece in pieces {
            piece.id = project.allocate_clip_id();
            added.push(piece);
        }
    }
    let first = touched
        .iter()
        .min_by_key(|clip| (clip.start, clip.id))
        .ok_or(Invalid::NothingToReplace)?;
    let track = first.track;
    if !removed.is_empty() {
        edits.push(Edit::RemoveClips { ids: removed });
    }
    if !replaced.is_empty() {
        edits.push(Edit::ReplaceClips { clips: replaced });
    }
    if !added.is_empty() {
        edits.push(Edit::AddClips { clips: added });
    }
    Ok(Removal {
        edits,
        clips: touched.iter().map(|clip| clip.id).collect(),
        track,
    })
}

/// A pattern to add at a selector position.
struct NewPattern {
    pattern: studio_core::Pattern,
    index: usize,
}

/// A copy of pattern `id` without the lanes `played` names, right after it.
/// `earlier` copies were made before this one and are not in the project
/// yet.
fn pattern_without(
    project: &mut Project,
    id: PatternId,
    earlier: usize,
    played: &impl Fn(ChannelId) -> bool,
) -> Result<NewPattern, EditError> {
    let index = project
        .pattern_index(id)
        .ok_or(EditError::PatternNotFound(id))?;
    let mut pattern = project.patterns[index].clone();
    let names = project.patterns.iter().map(|other| other.name.as_str());
    pattern.name = unique_name(&pattern.name, names);
    pattern.id = project.allocate_pattern_id();
    pattern.lanes.retain(|lane| !played(lane.channel));
    for note in pattern.lanes.iter_mut().flat_map(|lane| &mut lane.notes) {
        note.id = project.allocate_note_id();
    }
    let count = project.patterns.len() + earlier;
    Ok(NewPattern {
        pattern,
        index: (index + 1).min(count),
    })
}

/// What is left of `clip`: the parts before and after `range`, and the part
/// inside it playing `inside`, if anything.
fn cut_around(
    project: &Project,
    clip: Clip,
    range: RenderRange,
    inside: Option<ClipSource>,
) -> Result<Vec<Clip>, ControlError> {
    let tempo = project.tempo;
    let scale = match clip.source {
        ClipSource::Audio { channel, .. } => sample_rate_of(project, channel, &AudioProbes::new())?
            .map_or(1.0, |rate| frames_per_tick(rate, tempo)),
        _ => 1.0,
    };
    let mut pieces = Vec::with_capacity(3);
    let mut middle = clip;
    if let Some((before, rest)) = split_clip(middle, range.start, scale, tempo) {
        pieces.push(before);
        middle = rest;
    }
    let after = split_clip(middle, range.end, scale, tempo);
    if let Some((left, _)) = after {
        middle = left;
    }
    if let (Some(ClipSource::Pattern { pattern, .. }), ClipSource::Pattern { offset, .. }) =
        (inside, middle.source)
    {
        middle.source = ClipSource::Pattern { pattern, offset };
        pieces.push(middle);
    }
    pieces.extend(after.map(|(_, rest)| rest));
    Ok(pieces)
}
