//! Playlist track and clip commands.

use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{
    AudioClipParams, Bpm, CENTS_PER_SEMITONE, CLIP_GAIN_MILLIBELS_MAX, CLIP_GAIN_MILLIBELS_MIN,
    CLIP_PITCH_CENTS_MAX, CLIP_PITCH_CENTS_MIN, Channel, ChannelField, ChannelId, ChannelKind,
    ChopGrid, Clip, ClipId, ClipSource, ClipStretch, Edit, EditError, LoopRegion, MILLIBELS_PER_DB,
    MarkerField, MarkerId, MixerTrackIndex, PlaylistTrackField, PlaylistTrackId, Project,
    STRETCH_RATIO_MAX, STRETCH_RATIO_MIN, Tick, TimeSignature, chop_clip,
};

use super::samples::{audio_length, sample_for};
use super::types::{AudioProbes, Built};
use super::validate;
use crate::command::{ClipMove, ClipResize, PatternClipSpec, PlaylistTrackSetting};
use crate::config::{
    CLIPS_FIELD, MOVES_FIELD, NO_MARKER_SIGNATURE, RESIZES_FIELD, SIGNATURE_SEPARATOR,
};
use crate::error::{ControlError, Invalid};
use crate::model::{ClipStretchSpec, FadeCurveSpec, StretchModeSpec};
use crate::query::clip_summary;
use crate::view::{ClipSourceView, Response};

pub(super) fn add_track(
    project: &mut Project,
    name: Option<String>,
    index: Option<usize>,
) -> Result<Built, ControlError> {
    let index = index.unwrap_or(project.playlist.tracks.len());
    let (track, edit) = studio_core::insert_playlist_track(project, index, name)?;
    Ok(Built::new(vec![edit], Response::TrackAdded { track }))
}

pub(super) fn clone_track(
    project: &mut Project,
    id: PlaylistTrackId,
) -> Result<Built, ControlError> {
    validate::track(project, id)?;
    let (track, edits) = studio_core::clone_playlist_track(project, id)?;
    Ok(Built::new(edits, Response::TrackAdded { track }))
}

pub(super) fn delete_track(project: &Project, id: PlaylistTrackId) -> Result<Built, ControlError> {
    validate::track(project, id)?;
    Ok(Built::done(vec![Edit::RemovePlaylistTrack { id }]))
}

pub(super) fn set_track(
    project: &Project,
    id: PlaylistTrackId,
    setting: PlaylistTrackSetting,
) -> Result<Built, ControlError> {
    validate::track(project, id)?;
    let field = match setting {
        PlaylistTrackSetting::Name(name) => PlaylistTrackField::Name(name),
        PlaylistTrackSetting::Color(color) => PlaylistTrackField::Color(color),
        PlaylistTrackSetting::Muted(muted) => PlaylistTrackField::Muted(muted),
        PlaylistTrackSetting::Mode(mode) => PlaylistTrackField::Mode(mode.into()),
        PlaylistTrackSetting::MuteLocked(locked) => PlaylistTrackField::MuteLocked(locked),
        PlaylistTrackSetting::Icon(icon) => PlaylistTrackField::Icon(icon.into()),
        PlaylistTrackSetting::Grouped(grouped) => PlaylistTrackField::Grouped(grouped),
    };
    Ok(Built::done(vec![Edit::SetPlaylistTrack { id, field }]))
}

pub(super) fn auto_name_track(
    project: &Project,
    id: PlaylistTrackId,
) -> Result<Built, ControlError> {
    Ok(Built::done(studio_core::auto_name_playlist_track(
        project, id,
    )?))
}

pub(super) fn solo_track(project: &Project, id: PlaylistTrackId) -> Result<Built, ControlError> {
    Ok(Built::done(studio_core::solo_playlist_track(project, id)?))
}

pub(super) fn place_patterns(
    project: &mut Project,
    specs: &[PatternClipSpec],
) -> Result<Built, ControlError> {
    let mut clips = Vec::with_capacity(specs.len());
    for (index, spec) in specs.iter().enumerate() {
        validate::track(project, spec.track)?;
        let pattern = validate::pattern(project, spec.pattern)?;
        let length = match spec.length {
            Some(length) => {
                validate::length(length).map_err(|error| error.at(CLIPS_FIELD, index))?
            }
            None => pattern.length_ticks(project.time_signature),
        };
        validate::song_end(spec.start, length).map_err(|error| error.at(CLIPS_FIELD, index))?;
        clips.push(Clip {
            id: project.allocate_clip_id(),
            track: spec.track,
            start: spec.start,
            length,
            source: ClipSource::Pattern {
                pattern: spec.pattern,
                offset: Tick::ZERO,
            },
            muted: false,
        });
    }
    let response = Response::ClipsPlaced {
        clips: clips.iter().map(|clip| clip.id).collect(),
    };
    Ok(Built::new(vec![Edit::AddClips { clips }], response))
}

/// The audio clip channel for a sample: an existing one, rerouted if asked,
/// or a new one.
pub(super) fn audio_channel(
    project: &mut Project,
    path: &Path,
    route: Option<MixerTrackIndex>,
    edits: &mut Vec<Edit>,
) -> Result<(studio_core::ChannelId, studio_core::SampleId), ControlError> {
    if let Some(track) = route {
        validate::mixer_track(project, track)?;
    }
    let sample = sample_for(project, path, edits)?;
    let existing = project.channels.iter().find(
        |channel| matches!(channel.kind, ChannelKind::AudioClip { sample: used } if used == sample),
    );
    if let Some(channel) = existing {
        let id = channel.id;
        if let Some(track) = route.filter(|track| *track != channel.mixer_track) {
            edits.push(Edit::SetChannel {
                id,
                field: ChannelField::MixerTrack(track),
            });
        }
        return Ok((id, sample));
    }
    let id = project.allocate_channel_id();
    let name = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let mut channel = Channel::sampler(id, name);
    channel.kind = ChannelKind::AudioClip { sample };
    channel.mixer_track = route.unwrap_or(MixerTrackIndex::MASTER);
    edits.push(Edit::AddChannel {
        channel,
        index: project.channels.len(),
    });
    Ok((id, sample))
}

pub(super) fn place_audio(
    project: &mut Project,
    track: PlaylistTrackId,
    path: &Path,
    start: Tick,
    length: Option<Tick>,
    route: Option<MixerTrackIndex>,
    probes: &AudioProbes,
) -> Result<Built, ControlError> {
    validate::track(project, track)?;
    let length = match length {
        Some(length) => validate::length(length)?,
        None => {
            crate::apply::check_sample_path(path)?;
            audio_length(project, path, probes)?
        }
    };
    validate::song_end(start, length)?;
    let mut edits = Vec::new();
    let (channel, sample) = audio_channel(project, path, route, &mut edits)?;
    let clip = Clip {
        id: project.allocate_clip_id(),
        track,
        start,
        length,
        source: ClipSource::Audio {
            channel,
            offset_frames: 0,
            audio: Default::default(),
        },
        muted: false,
    };
    let response = Response::AudioClipPlaced {
        clip: clip.id,
        channel,
        sample,
        length,
    };
    edits.push(Edit::AddClips { clips: vec![clip] });
    Ok(Built::new(edits, response))
}

pub(super) fn move_clips(project: &Project, moves: &[ClipMove]) -> Result<Built, ControlError> {
    let mut clips = Vec::with_capacity(moves.len());
    for (index, movement) in moves.iter().enumerate() {
        let mut clip = *project
            .clip(movement.clip)
            .ok_or(studio_core::EditError::ClipNotFound(movement.clip))?;
        validate::song_end(movement.start, clip.length)
            .map_err(|error| error.at(MOVES_FIELD, index))?;
        clip.start = movement.start;
        if let Some(track) = movement.track {
            validate::track(project, track)?;
            clip.track = track;
        }
        clips.push(clip);
    }
    Ok(Built::done(vec![Edit::ReplaceClips { clips }]))
}

pub(super) fn resize_clips(
    project: &Project,
    resizes: &[ClipResize],
) -> Result<Built, ControlError> {
    let mut clips = Vec::with_capacity(resizes.len());
    for (index, resize) in resizes.iter().enumerate() {
        let mut clip = *project
            .clip(resize.clip)
            .ok_or(studio_core::EditError::ClipNotFound(resize.clip))?;
        clip.length =
            validate::length(resize.length).map_err(|error| error.at(RESIZES_FIELD, index))?;
        validate::song_end(clip.start, clip.length)
            .map_err(|error| error.at(RESIZES_FIELD, index))?;
        clips.push(clip);
    }
    Ok(Built::done(vec![Edit::ReplaceClips { clips }]))
}

pub(super) fn delete_clips(project: &Project, ids: Vec<ClipId>) -> Result<Built, ControlError> {
    if let Some(missing) = ids.iter().find(|id| project.clip(**id).is_none()) {
        return Err(studio_core::EditError::ClipNotFound(*missing).into());
    }
    Ok(Built::done(vec![Edit::RemoveClips { ids }]))
}

pub(super) fn make_unique(project: &mut Project, ids: &[ClipId]) -> Result<Built, ControlError> {
    let edits = studio_core::make_unique(project, ids)?;
    let copies: std::collections::HashMap<ClipId, Clip> = edits
        .iter()
        .filter_map(|edit| match edit {
            Edit::ReplaceClips { clips } => Some(clips),
            _ => None,
        })
        .flatten()
        .map(|clip| (clip.id, *clip))
        .collect();
    let clips = ids
        .iter()
        .filter_map(|id| copies.get(id))
        .map(clip_summary)
        .collect();
    Ok(Built::new(edits, Response::ClipsMadeUnique { clips }))
}

/// FL's clip menu Chop. An audio clip's pieces advance through the sample
/// at the file's own sample rate, since `offset_frames` counts sample frames.
pub(super) fn chop_clips(
    project: &mut Project,
    ids: &[ClipId],
    grid: ChopGrid,
    probes: &AudioProbes,
) -> Result<Built, ControlError> {
    let every = grid.ticks(project.time_signature);
    let tempo = project.tempo;
    let mut replaced = Vec::new();
    let mut added = Vec::new();
    let mut summaries = Vec::new();
    for id in ids {
        let clip = *project.clip(*id).ok_or(EditError::ClipNotFound(*id))?;
        let frames_per_tick = match clip.source {
            ClipSource::Audio { channel, .. } => sample_rate_of(project, channel, probes)?
                .map_or(1.0, |rate| frames_per_tick(rate, tempo)),
            _ => 1.0,
        };
        let mut pieces = chop_clip(clip, every, frames_per_tick, tempo).into_iter();
        let Some(first) = pieces.next() else {
            continue;
        };
        replaced.push(first);
        summaries.push(clip_summary(&first));
        for mut piece in pieces {
            piece.id = project.allocate_clip_id();
            added.push(piece);
            summaries.push(clip_summary(&piece));
        }
    }
    if added.is_empty() {
        return Err(Invalid::NothingToChop.into());
    }
    let edits = vec![
        Edit::ReplaceClips { clips: replaced },
        Edit::AddClips { clips: added },
    ];
    Ok(Built::new(
        edits,
        Response::ClipsChopped { clips: summaries },
    ))
}

/// The sample rate of the file an audio clip channel plays, if it has one.
pub(crate) fn sample_rate_of(
    project: &Project,
    channel: ChannelId,
    probes: &AudioProbes,
) -> Result<Option<u32>, ControlError> {
    let Some(ChannelKind::AudioClip { sample }) = project.channel(channel).map(|c| &c.kind) else {
        return Ok(None);
    };
    let Some(path) = project.sample(*sample).map(|sample| sample.path.clone()) else {
        return Ok(None);
    };
    let info = match probes.get(&path) {
        Some(info) => info.clone(),
        None => studio_media::probe_info(&path)?,
    };
    Ok(Some(info.sample_rate))
}

pub(super) fn set_source(
    project: &Project,
    id: ClipId,
    source: ClipSourceView,
) -> Result<Built, ControlError> {
    let mut clip = *project.clip(id).ok_or(EditError::ClipNotFound(id))?;
    clip.source = match source {
        ClipSourceView::Pattern { pattern, offset } => {
            validate::pattern(project, pattern)?;
            ClipSource::Pattern { pattern, offset }
        }
        ClipSourceView::Audio {
            channel,
            offset_frames,
        } => {
            let audio = project
                .channel(channel)
                .is_some_and(|found| matches!(found.kind, ChannelKind::AudioClip { .. }));
            if !audio {
                return Err(EditError::ChannelNotFound(channel).into());
            }
            // A new channel or offset keeps the clip's fades and stretch.
            let audio = match clip.source {
                ClipSource::Audio { audio, .. } => audio,
                _ => Default::default(),
            };
            ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            }
        }
        ClipSourceView::Automation { automation, offset } => {
            project
                .automation(automation)
                .ok_or(EditError::AutomationNotFound(automation))?;
            ClipSource::Automation { automation, offset }
        }
    };
    Ok(Built::done(vec![Edit::ReplaceClips { clips: vec![clip] }]))
}

/// Fields of `SetAudioClipFades`; `None` keeps the value.
pub(super) struct FadeChange {
    pub(super) fade_in: Option<Tick>,
    pub(super) fade_out: Option<Tick>,
    pub(super) fade_in_curve: Option<FadeCurveSpec>,
    pub(super) fade_out_curve: Option<FadeCurveSpec>,
}

/// Fields of `SetAudioClipStretch`; `None` keeps the value.
pub(super) struct StretchChange {
    pub(super) stretch: Option<ClipStretchSpec>,
    pub(super) semitones: Option<i16>,
    pub(super) cents: Option<i16>,
    pub(super) resize: bool,
    pub(super) reverse: Option<bool>,
    pub(super) varispeed: Option<bool>,
    pub(super) stretch_mode: Option<StretchModeSpec>,
    pub(super) source_bpm: Option<f64>,
    pub(super) follow_tempo: Option<bool>,
}

fn audio_clip(project: &Project, id: ClipId) -> Result<(Clip, AudioClipParams), ControlError> {
    let clip = *project.clip(id).ok_or(EditError::ClipNotFound(id))?;
    match clip.source {
        ClipSource::Audio { audio, .. } => Ok((clip, audio)),
        _ => Err(Invalid::NotAudioClip(id.0).into()),
    }
}

fn with_audio(mut clip: Clip, audio: AudioClipParams) -> Built {
    if let ClipSource::Audio { audio: target, .. } = &mut clip.source {
        *target = audio;
    }
    let response = Response::AudioClipSet {
        clip: clip_summary(&clip),
    };
    Built::new(vec![Edit::ReplaceClips { clips: vec![clip] }], response)
}

pub(super) fn set_fades(
    project: &Project,
    id: ClipId,
    change: FadeChange,
) -> Result<Built, ControlError> {
    let (clip, mut audio) = audio_clip(project, id)?;
    let fit = |fade: Tick| {
        if fade > clip.length {
            Err(Invalid::FadeLength {
                fade: fade.0,
                length: clip.length.0,
            })
        } else {
            Ok(fade)
        }
    };
    if let Some(fade) = change.fade_in {
        audio.fade_in = fit(fade)?;
    }
    if let Some(fade) = change.fade_out {
        audio.fade_out = fit(fade)?;
    }
    if let Some(curve) = change.fade_in_curve {
        audio.fade_in_curve = curve.into();
    }
    if let Some(curve) = change.fade_out_curve {
        audio.fade_out_curve = curve.into();
    }
    Ok(with_audio(clip, audio))
}

pub(super) fn set_stretch(
    project: &Project,
    id: ClipId,
    change: StretchChange,
) -> Result<Built, ControlError> {
    let (mut clip, mut audio) = audio_clip(project, id)?;
    let before = audio.time_ratio(project.tempo);
    if change.semitones.is_some() || change.cents.is_some() {
        // The kept part comes from the current shift split at the nearest
        // semitone, so 680 cents is 7 semitones and -20 cents.
        let current = f64::from(audio.pitch_cents) / f64::from(CENTS_PER_SEMITONE);
        let nearest = current.round() as i16;
        let semitones = change.semitones.unwrap_or(nearest);
        let cents = change
            .cents
            .unwrap_or(audio.pitch_cents - nearest * CENTS_PER_SEMITONE);
        let total = i32::from(semitones) * i32::from(CENTS_PER_SEMITONE) + i32::from(cents);
        let range = i32::from(CLIP_PITCH_CENTS_MIN)..=i32::from(CLIP_PITCH_CENTS_MAX);
        if !range.contains(&total) || cents.unsigned_abs() > CENTS_PER_SEMITONE.unsigned_abs() {
            return Err(Invalid::ClipPitch(total).into());
        }
        audio.pitch_cents = i16::try_from(total).map_err(|_| Invalid::ClipPitch(total))?;
    }
    if let Some(stretch) = change.stretch {
        audio.set_stretch(match stretch {
            ClipStretchSpec::Off => ClipStretch::Off,
            ClipStretchSpec::Ratio { ratio } => {
                let range = STRETCH_RATIO_MIN..=STRETCH_RATIO_MAX;
                if !ratio.is_finite() || !range.contains(&ratio) {
                    return Err(Invalid::ClipStretch(ratio).into());
                }
                ClipStretch::from_ratio(ratio)
            }
            ClipStretchSpec::Tempo { source_bpm } => {
                ClipStretch::from_source_tempo(Bpm(validate::tempo(source_bpm)?))
            }
        });
    }
    if let Some(bpm) = change.source_bpm {
        audio.set_source_bpm(Bpm(validate::tempo(bpm)?));
    }
    if let Some(follow) = change.follow_tempo
        && !audio.set_follow_tempo(follow)
    {
        return Err(Invalid::NoSourceTempo(id.0).into());
    }
    if let Some(reverse) = change.reverse {
        audio.reverse = reverse;
    }
    if let Some(varispeed) = change.varispeed {
        audio.varispeed = varispeed;
    }
    if let Some(mode) = change.stretch_mode {
        audio.stretch_mode = mode.into();
    }
    let after = audio.time_ratio(project.tempo);
    if change.resize && after != before {
        let length = (clip.length.0 as f64 * after / before).round() as u64;
        clip.length = Tick(length.max(1));
        audio.fade_in = audio.fade_in.min(clip.length);
        audio.fade_out = audio.fade_out.min(clip.length);
    }
    Ok(with_audio(clip, audio))
}

pub(super) fn set_gain(project: &Project, id: ClipId, gain_db: f32) -> Result<Built, ControlError> {
    let (clip, mut audio) = audio_clip(project, id)?;
    let millibels = gain_db * MILLIBELS_PER_DB;
    let range = f32::from(CLIP_GAIN_MILLIBELS_MIN)..=f32::from(CLIP_GAIN_MILLIBELS_MAX);
    if !millibels.is_finite() || !range.contains(&millibels) {
        return Err(Invalid::ClipGain(gain_db).into());
    }
    audio.gain_millibels = millibels.round() as i16;
    Ok(with_audio(clip, audio))
}

pub(super) fn set_muted(
    project: &Project,
    ids: &[ClipId],
    muted: bool,
) -> Result<Built, ControlError> {
    let clips = ids
        .iter()
        .map(|&id| {
            let mut clip = *project.clip(id).ok_or(EditError::ClipNotFound(id))?;
            clip.muted = muted;
            Ok(clip)
        })
        .collect::<Result<Vec<_>, ControlError>>()?;
    Ok(Built::done(vec![Edit::ReplaceClips { clips }]))
}

pub(super) fn add_marker(project: &mut Project, at: Tick, name: Option<String>) -> Built {
    let (marker, edit) = studio_core::new_marker(project, at, name);
    Built::new(vec![edit], Response::MarkerAdded { marker })
}

fn check_marker(project: &Project, id: MarkerId) -> Result<(), ControlError> {
    if project
        .playlist
        .markers
        .iter()
        .any(|marker| marker.id == id)
    {
        Ok(())
    } else {
        Err(EditError::MarkerNotFound(id).into())
    }
}

pub(super) fn set_marker(
    project: &Project,
    id: MarkerId,
    name: Option<String>,
    at: Option<Tick>,
    action: Option<crate::model::MarkerActionSpec>,
    signature: Option<&str>,
) -> Result<Built, ControlError> {
    check_marker(project, id)?;
    let signature = signature.map(marker_signature).transpose()?;
    let edits = name
        .map(MarkerField::Name)
        .into_iter()
        .chain(at.map(MarkerField::At))
        .chain(action.map(|action| MarkerField::Action(action.into())))
        .chain(signature.map(MarkerField::Signature))
        .map(|field| Edit::SetMarker { id, field })
        .collect();
    Ok(Built::done(edits))
}

/// A marker time signature written as "3/4", or none for "none".
fn marker_signature(text: &str) -> Result<Option<TimeSignature>, ControlError> {
    let text = text.trim();
    if text.eq_ignore_ascii_case(NO_MARKER_SIGNATURE) {
        return Ok(None);
    }
    let parse = |part: &str| part.trim().parse::<u8>().unwrap_or(0);
    let (numerator, denominator) = text
        .split_once(SIGNATURE_SEPARATOR)
        .map_or((0, 0), |(n, d)| (parse(n), parse(d)));
    let signature = TimeSignature {
        numerator,
        denominator,
    };
    if signature.is_valid() {
        Ok(Some(signature))
    } else {
        Err(Invalid::TimeSignature(numerator, denominator).into())
    }
}

pub(super) fn delete_marker(project: &Project, id: MarkerId) -> Result<Built, ControlError> {
    check_marker(project, id)?;
    Ok(Built::done(vec![Edit::RemoveMarker { id }]))
}

pub(super) fn set_loop_region(start: Tick, end: Tick) -> Result<Built, ControlError> {
    if end <= start {
        return Err(Invalid::EmptyRange {
            start: start.0,
            end: end.0,
        }
        .into());
    }
    validate::song_end(end, Tick::ZERO)?;
    let region = LoopRegion::between(start, end);
    Ok(Built::done(vec![Edit::SetLoopRegion { region }]))
}

pub(super) fn clear_loop_region() -> Built {
    Built::done(vec![Edit::SetLoopRegion { region: None }])
}
