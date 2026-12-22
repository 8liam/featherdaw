//! Entry points: plan, apply, apply a batch, apply and record.

use std::borrow::Cow;

use studio_core::{ControllerLink, Edit, EditError, EditLabel, ProcessorKey, Project};
use studio_plugin::config::{AU_PREFIX, CLAP_PREFIX, VST3_PREFIX};
use studio_project::History;

use super::config::labels;
use super::types::{Applied, AudioProbes, Built, Planned, UndoStep};
use super::{
    automation, chain, channels, controllers, kits, midi, mixer, note_tools, notes, patterns,
    performance, playlist, presets, rack, samples, song,
};
use crate::command::{Command, ControllerLinkSpec};
use crate::config::{BATCH_LABEL, MAX_BATCH_COMMANDS};
use crate::error::{ControlError, Invalid};
use crate::hints::explain;
use crate::model::ProcessorOwner;
use crate::view::Response;

/// Validates `command` against `project` and turns it into one labelled
/// `Edit::Batch` without applying it. Only the id counter changes.
///
/// The app applies the edit through its own store so the change is recorded
/// and announced like any other edit.
pub fn plan(project: &mut Project, command: Command) -> Result<Planned, ControlError> {
    plan_probed(project, command, &AudioProbes::new())
}

fn plan_probed(
    project: &mut Project,
    command: Command,
    probes: &AudioProbes,
) -> Result<Planned, ControlError> {
    let label = label_of(&command);
    let Built { edits, response } = build(project, command, probes)?;
    Ok(Planned {
        edit: Edit::Batch {
            label: EditLabel(Cow::Borrowed(label)),
            edits,
        },
        response,
    })
}

/// Plans and applies one command. On error the project is unchanged.
pub fn apply(project: &mut Project, command: Command) -> Result<Applied, ControlError> {
    apply_probed(project, command, &AudioProbes::new())
}

/// `apply` with audio files read ahead by `probe_audio_clips`.
pub fn apply_probed(
    project: &mut Project,
    command: Command,
    probes: &AudioProbes,
) -> Result<Applied, ControlError> {
    let ids = project.id_counter();
    let result = plan_probed(project, command, probes)
        .and_then(|Planned { edit, response }| Ok((response, apply_edit(project, edit)?)));
    match result {
        Ok((response, undo)) => Ok(Applied { response, undo }),
        Err(error) => {
            project.restore_id_counter(ids);
            Err(explain(project, error))
        }
    }
}

/// Applies commands in order as one undo step. Later commands see the
/// changes of earlier ones. If any fails, the earlier ones are rolled back
/// and the project is unchanged.
pub fn apply_batch(
    project: &mut Project,
    label: Option<String>,
    commands: Vec<Command>,
) -> Result<Applied, ControlError> {
    apply_batch_probed(project, label, commands, &AudioProbes::new())
}

/// `apply_batch` with audio files read ahead by `probe_audio_clips`.
pub fn apply_batch_probed(
    project: &mut Project,
    label: Option<String>,
    commands: Vec<Command>,
    probes: &AudioProbes,
) -> Result<Applied, ControlError> {
    if commands.len() > MAX_BATCH_COMMANDS {
        return Err(Invalid::BatchTooLong(commands.len(), MAX_BATCH_COMMANDS).into());
    }
    let ids = project.id_counter();
    let mut inverses = Vec::with_capacity(commands.len());
    let mut responses = Vec::with_capacity(commands.len());
    for command in commands {
        match apply_probed(project, command, probes) {
            Ok(applied) => {
                inverses.extend(applied.undo.map(|undo| undo.inverse));
                responses.push(applied.response);
            }
            Err(error) => {
                roll_back(project, inverses);
                project.restore_id_counter(ids);
                return Err(error);
            }
        }
    }
    let label = EditLabel(label.map_or(Cow::Borrowed(BATCH_LABEL), Cow::Owned));
    let undo = (!inverses.is_empty()).then(|| {
        inverses.reverse();
        UndoStep {
            label: label.clone(),
            inverse: Edit::Batch {
                label,
                edits: inverses,
            },
        }
    });
    Ok(Applied {
        response: Response::Batch { responses },
        undo,
    })
}

/// Applies one command and records it in `history` as one undo step.
pub fn apply_recorded(
    project: &mut Project,
    history: &mut History,
    command: Command,
) -> Result<Response, ControlError> {
    let applied = apply(project, command)?;
    if let Some(undo) = applied.undo {
        history.record(undo.label, undo.inverse);
    }
    Ok(applied.response)
}

/// Applies one edit, unless it is an empty batch.
pub(crate) fn apply_edit(
    project: &mut Project,
    edit: Edit,
) -> Result<Option<UndoStep>, ControlError> {
    if matches!(&edit, Edit::Batch { edits, .. } if edits.is_empty()) {
        return Ok(None);
    }
    let label = edit.label();
    let inverse = studio_core::apply(project, edit)?;
    Ok(Some(UndoStep { label, inverse }))
}

/// Applies ready edits as one step labelled `label` and answers with
/// `response`. On error the project is unchanged apart from its id counter.
pub(crate) fn apply_edits(
    project: &mut Project,
    label: &'static str,
    edits: Vec<Edit>,
    response: Response,
) -> Result<Applied, ControlError> {
    let label = EditLabel(Cow::Borrowed(label));
    let undo = apply_edit(project, Edit::Batch { label, edits })?;
    Ok(Applied { response, undo })
}

/// One undo step for two applied one after the other, named after the later.
pub(crate) fn merge_undo(earlier: Option<UndoStep>, later: Option<UndoStep>) -> Option<UndoStep> {
    let (earlier, later) = match (earlier, later) {
        (Some(earlier), Some(later)) => (earlier, later),
        (earlier, later) => return earlier.or(later),
    };
    let label = later.label;
    Some(UndoStep {
        label: label.clone(),
        inverse: Edit::Batch {
            label,
            edits: vec![later.inverse, earlier.inverse],
        },
    })
}

fn roll_back(project: &mut Project, inverses: Vec<Edit>) {
    for inverse in inverses.into_iter().rev() {
        // The inverse of an edit that just succeeded applies to the same state.
        if let Err(error) = studio_core::apply(project, inverse) {
            tracing::error!(%error, "could not roll back part of a failed batch");
        }
    }
}

// One arm per command, so the compiler checks that every command is handled.
fn build(
    project: &mut Project,
    command: Command,
    probes: &AudioProbes,
) -> Result<Built, ControlError> {
    match command {
        Command::SetTempo { bpm } => song::set_tempo(bpm),
        Command::SetTimeSignature {
            numerator,
            denominator,
        } => song::set_time_signature(numerator, denominator),
        Command::AddSamplerChannel {
            name,
            sample,
            mixer_track,
            root_key,
        } => channels::add_sampler(project, name, &sample, mixer_track, root_key),
        Command::AddInstrumentChannel {
            name,
            processor,
            mixer_track,
            preset,
        } => channels::add_instrument(project, name, processor, mixer_track, preset.as_ref()),
        Command::AddLayerChannel { name, children } => channels::add_layer(project, name, children),
        Command::SetChannel { channel, setting } => channels::set(project, channel, setting),
        Command::DeleteChannel { channel } => channels::delete(project, channel),
        Command::CreatePattern {
            name,
            color,
            length_steps,
            index,
        } => patterns::create(project, name, color, length_steps, index),
        Command::MovePattern { pattern, to } => patterns::reorder(project, pattern, to),
        Command::SetPattern { pattern, setting } => patterns::set(project, pattern, setting),
        Command::TransposePattern { pattern, semitones } => {
            patterns::transpose(project, pattern, semitones)
        }
        Command::DeletePattern { pattern } => patterns::delete(project, pattern),
        Command::SetSteps {
            pattern,
            channel,
            steps,
            velocity,
        } => notes::set_steps(project, pattern, channel, &steps, velocity),
        Command::WriteNotes {
            pattern,
            channel,
            notes,
            mode,
        } => notes::write(project, pattern, channel, &notes, mode),
        Command::ClearNotes {
            pattern,
            channel,
            selection,
        } => notes::clear(project, pattern, channel, selection),
        Command::TransformNotes {
            pattern,
            channel,
            selection,
            filter,
            tool,
        } => note_tools::transform(project, pattern, channel, selection, filter, &tool),
        Command::AddPlaylistTrack { name, index } => playlist::add_track(project, name, index),
        Command::DeletePlaylistTrack { track } => playlist::delete_track(project, track),
        Command::ClonePlaylistTrack { track } => playlist::clone_track(project, track),
        Command::SetPlaylistTrack { track, setting } => {
            playlist::set_track(project, track, setting)
        }
        Command::SoloPlaylistTrack { track } => playlist::solo_track(project, track),
        Command::AutoNamePlaylistTrack { track } => playlist::auto_name_track(project, track),
        Command::PlacePatternClips { clips } => playlist::place_patterns(project, &clips),
        Command::PlaceAudioClip {
            track,
            sample,
            start,
            length,
            mixer_track,
        } => playlist::place_audio(project, track, &sample, start, length, mixer_track, probes),
        Command::MoveClips { moves } => playlist::move_clips(project, &moves),
        Command::ResizeClips { resizes } => playlist::resize_clips(project, &resizes),
        Command::DeleteClips { clips } => playlist::delete_clips(project, clips),
        Command::MakeClipsUnique { clips } => playlist::make_unique(project, &clips),
        Command::ChopClips { clips, grid } => {
            playlist::chop_clips(project, &clips, grid.into(), probes)
        }
        Command::SetClipSource { clip, source } => playlist::set_source(project, clip, source),
        Command::SetAudioClipFades {
            clip,
            fade_in,
            fade_out,
            fade_in_curve,
            fade_out_curve,
        } => playlist::set_fades(
            project,
            clip,
            playlist::FadeChange {
                fade_in,
                fade_out,
                fade_in_curve,
                fade_out_curve,
            },
        ),
        Command::SetAudioClipStretch {
            clip,
            stretch,
            semitones,
            cents,
            resize,
            reverse,
            varispeed,
            stretch_mode,
            source_bpm,
            follow_tempo,
        } => playlist::set_stretch(
            project,
            clip,
            playlist::StretchChange {
                stretch,
                semitones,
                cents,
                resize: resize.unwrap_or(true),
                reverse,
                varispeed,
                stretch_mode,
                source_bpm,
                follow_tempo,
            },
        ),
        Command::SetAudioClipGain { clip, gain_db } => playlist::set_gain(project, clip, gain_db),
        Command::SetClipsMuted { clips, muted } => playlist::set_muted(project, &clips, muted),
        Command::AddTimeMarker { at, name } => Ok(playlist::add_marker(project, at, name)),
        Command::SetTimeMarker {
            marker,
            name,
            at,
            action,
            signature,
        } => playlist::set_marker(project, marker, name, at, action, signature.as_deref()),
        Command::DeleteTimeMarker { marker } => playlist::delete_marker(project, marker),
        Command::SetLoopRegion { start, end } => playlist::set_loop_region(start, end),
        Command::ClearLoopRegion => Ok(playlist::clear_loop_region()),
        Command::SetLaunchSlot {
            track,
            scene,
            content,
            mode,
            key,
        } => performance::set_slot(project, track, scene, content, mode, key),
        Command::SetPerformanceMode { enabled, quantize } => {
            Ok(performance::set_mode(project, enabled, quantize))
        }
        Command::SetMixerTrack { track, setting } => mixer::set_track(project, track, setting),
        Command::SetMixerSend {
            track,
            to,
            level,
            sidechain,
        } => mixer::set_send(project, track, to, level, sidechain),
        Command::AddEffect {
            track,
            processor,
            index,
        } => mixer::add_effect(project, track, processor, index),
        Command::RemoveEffect { slot } => mixer::remove_effect(project, slot),
        Command::MoveEffect { slot, index } => mixer::move_effect(project, slot, index),
        Command::ReplaceEffect { slot, processor } => {
            mixer::replace_effect(project, slot, processor)
        }
        Command::UnmuteAllMixerTracks => Ok(mixer::unmute_all(project)),
        Command::SetEffect { slot, setting } => mixer::set_effect(project, slot, setting),
        Command::SetProcessorParam {
            owner,
            param,
            value,
        } => mixer::set_param(project, owner, param, value),
        Command::SetEffectImpulse {
            slot,
            file,
            stretch,
        } => mixer::set_impulse(project, slot, file.as_deref(), stretch),
        Command::EditChain { owner, ops } => chain::edit(project, owner, &ops),
        Command::SetStutterPattern {
            slot,
            pattern,
            volume,
            time,
        } => mixer::set_stutter_pattern(project, slot, pattern, volume, time),
        Command::CreateAutomation {
            name,
            target,
            points,
            place,
            pattern,
        } => automation::create(project, name, target, &points, place, pattern),
        Command::SetAutomationPoints {
            automation,
            points,
            lfo,
        } => automation::set_points(project, automation, &points, lfo),
        Command::DeleteAutomation { automation } => automation::delete(project, automation),
        Command::CreatePeakController {
            source,
            name,
            targets,
        } => controllers::create(project, source, name, targets),
        Command::SetPeakController {
            controller,
            setting,
        } => controllers::set(project, controller, setting),
        Command::LinkPeakController { controller, target } => {
            controllers::link(project, controller, target)
        }
        Command::UnlinkPeakController { controller, target } => {
            controllers::unlink(project, controller, target)
        }
        Command::DeletePeakController { controller } => controllers::delete(project, controller),
        Command::CreateInternalController {
            kind,
            name,
            targets,
        } => controllers::create_internal(project, kind, name, targets),
        Command::SetInternalController {
            controller,
            setting,
        } => controllers::set_internal(project, controller, setting),
        Command::LinkInternalController {
            controller,
            target,
            output,
            min,
            max,
            curve,
        } => controllers::link_internal(
            project,
            controller,
            ControllerLinkSpec {
                target,
                output,
                min,
                max,
                curve,
            },
        ),
        Command::UnlinkInternalController { controller, target } => {
            controllers::unlink(project, controller, target)
        }
        Command::DeleteInternalController { controller } => {
            controllers::delete(project, controller)
        }
        Command::SetSwing { amount } => song::set_swing(amount),
        Command::SetMpe {
            mode,
            members,
            bend_range,
        } => song::set_mpe(project, mode, members, bend_range),
        Command::CloneChannel { channel } => rack::clone(project, channel),
        Command::MoveChannel { channel, index } => rack::move_to(project, channel, index),
        Command::FillSteps {
            pattern,
            channel,
            every,
            offset,
            velocity,
            key,
        } => rack::fill(project, pattern, channel, every, offset, velocity, key),
        Command::TransformSteps {
            pattern,
            channel,
            transform,
            key,
        } => rack::transform(project, pattern, channel, transform, key),
        Command::RenameChannelGroup { group, name } => rack::rename_group(project, &group, name),
        Command::AssignFreeMixerTrack { channel } => rack::assign_free_track(project, channel),
        Command::ImportMidi {
            path,
            channel,
            pattern,
            processor,
            replace,
            set_tempo,
        } => midi::import(
            project,
            &path,
            midi::ImportInto {
                channel,
                pattern,
                processor,
                replace,
                set_tempo,
            },
        ),
        Command::LinkController {
            cc,
            midi_channel,
            target,
            source,
            min,
            max,
            curve,
            pickup,
            encoder,
            feedback,
        } => midi::link(
            project,
            ControllerLink {
                midi_channel,
                cc,
                target: target.into(),
                source: source.into(),
                min: min.unwrap_or(0.0),
                max: max.unwrap_or(1.0),
                curve: curve.into(),
                pickup,
                encoder: encoder.into(),
                feedback,
            },
        ),
        Command::UnlinkController {
            cc,
            midi_channel,
            source,
        } => midi::unlink(project, cc, midi_channel, source.into()),
        Command::LoadSlicerLoop {
            channel,
            sample,
            slicing,
        } => kits::load_loop(project, channel, sample.as_deref(), &slicing),
        Command::LoadDrumPad {
            channel,
            pad,
            sample,
            layer,
        } => kits::load_pad(project, channel, pad, &sample, layer),
        Command::LoadGrainSample { channel, sample } => kits::load_grain(project, channel, &sample),
        Command::LoadPreset { owner, preset } => presets::load(project, owner, &preset),
        Command::RandomizeProcessor {
            owner,
            amount,
            seed,
        } => presets::randomize(project, owner, amount, seed),
        Command::SetPluginSandbox { owner, sandbox } => {
            let target = hosted_plugin(project, owner)?;
            Ok(Built::done(vec![Edit::SetProcessorSandbox {
                target,
                sandbox,
            }]))
        }
        Command::DumpSlices {
            pattern,
            channel,
            shuffle,
        } => kits::dump(project, pattern, channel, shuffle),
        Command::ReplaceSample { target, sample } => {
            samples::replace(project, target, &sample, probes)
        }
        Command::ChopPattern(spec) => kits::chop_pattern(project, &spec),
        Command::SelectTake { group, take } => Ok(Built::done(vec![Edit::SelectTake {
            group: studio_core::TakeGroupId(group),
            take,
        }])),
    }
}

/// The key of an owner that plays a CLAP, VST3 or Audio Unit plugin.
pub fn hosted_plugin(
    project: &Project,
    owner: ProcessorOwner,
) -> Result<ProcessorKey, ControlError> {
    let key = ProcessorKey::from(owner);
    let config = project.processor(key).ok_or(EditError::NoProcessor(key))?;
    let id = config.processor.as_str();
    if [CLAP_PREFIX, VST3_PREFIX, AU_PREFIX]
        .iter()
        .any(|prefix| id.starts_with(prefix))
    {
        Ok(key)
    } else {
        Err(Invalid::NotHosted(id.to_owned()).into())
    }
}

fn label_of(command: &Command) -> &'static str {
    match command {
        Command::SetTempo { .. } => labels::SET_TEMPO,
        Command::SetTimeSignature { .. } => labels::SET_TIME_SIGNATURE,
        Command::AddSamplerChannel { .. }
        | Command::AddInstrumentChannel { .. }
        | Command::AddLayerChannel { .. } => labels::ADD_CHANNEL,
        Command::SetChannel { .. } => labels::SET_CHANNEL,
        Command::DeleteChannel { .. } => labels::DELETE_CHANNEL,
        Command::CreatePattern { .. } => labels::CREATE_PATTERN,
        Command::MovePattern { .. } => labels::MOVE_PATTERN,
        Command::SetPattern { .. } => labels::SET_PATTERN,
        Command::TransposePattern { .. } => labels::TRANSPOSE_PATTERN,
        Command::DeletePattern { .. } => labels::DELETE_PATTERN,
        Command::SetSteps { .. } => labels::SET_STEPS,
        Command::WriteNotes { .. } => labels::WRITE_NOTES,
        Command::ClearNotes { .. } => labels::CLEAR_NOTES,
        Command::TransformNotes { .. } => labels::TRANSFORM_NOTES,
        Command::AddPlaylistTrack { .. } => labels::ADD_TRACK,
        Command::SetPlaylistTrack { .. } => labels::SET_TRACK,
        Command::SoloPlaylistTrack { .. } => labels::SOLO_TRACK,
        Command::AutoNamePlaylistTrack { .. } => labels::AUTO_NAME_TRACK,
        Command::PlacePatternClips { .. } => labels::PLACE_CLIPS,
        Command::PlaceAudioClip { .. } => labels::PLACE_AUDIO_CLIP,
        Command::MoveClips { .. } => labels::MOVE_CLIPS,
        Command::ResizeClips { .. } => labels::RESIZE_CLIPS,
        Command::DeleteClips { .. } => labels::DELETE_CLIPS,
        Command::DeletePlaylistTrack { .. } => labels::DELETE_TRACK,
        Command::ClonePlaylistTrack { .. } => labels::CLONE_TRACK,
        Command::MakeClipsUnique { .. } => labels::MAKE_UNIQUE,
        Command::ChopClips { .. } => labels::CHOP_CLIPS,
        Command::SetClipSource { .. } => labels::SET_CLIP_SOURCE,
        Command::SetAudioClipFades { .. } => labels::SET_CLIP_FADES,
        Command::SetAudioClipStretch { .. } => labels::SET_CLIP_STRETCH,
        Command::SetAudioClipGain { .. } => labels::SET_CLIP_GAIN,
        Command::SetClipsMuted { muted: true, .. } => labels::MUTE_CLIPS,
        Command::SetClipsMuted { muted: false, .. } => labels::UNMUTE_CLIPS,
        Command::AddTimeMarker { .. } => labels::ADD_MARKER,
        Command::SetTimeMarker { .. } => labels::SET_MARKER,
        Command::DeleteTimeMarker { .. } => labels::DELETE_MARKER,
        Command::SetLaunchSlot { .. } => labels::SET_LAUNCH_SLOT,
        Command::SetPerformanceMode { .. } => labels::SET_PERFORMANCE,
        Command::SetLoopRegion { .. } | Command::ClearLoopRegion => labels::SET_LOOP_REGION,
        Command::SetMixerTrack { .. } => labels::SET_MIXER_TRACK,
        Command::SetMixerSend { .. } => labels::SET_MIXER_SEND,
        Command::AddEffect { .. } => labels::ADD_EFFECT,
        Command::RemoveEffect { .. } => labels::REMOVE_EFFECT,
        Command::MoveEffect { .. } => labels::MOVE_EFFECT,
        Command::ReplaceEffect { .. } => labels::REPLACE_EFFECT,
        Command::UnmuteAllMixerTracks => labels::UNMUTE_ALL,
        Command::SetEffect { .. } => labels::SET_EFFECT,
        Command::SetProcessorParam { .. } => labels::SET_PARAM,
        Command::LoadPreset { .. } => labels::LOAD_PRESET,
        Command::RandomizeProcessor { .. } => labels::RANDOMIZE,
        Command::SetPluginSandbox { .. } => labels::SET_SANDBOX,
        Command::SetEffectImpulse { .. } => labels::SET_IMPULSE,
        Command::EditChain { .. } => labels::EDIT_CHAIN,
        Command::SetStutterPattern { .. } => labels::SET_STUTTER,
        Command::CreateAutomation { .. } => labels::CREATE_AUTOMATION,
        Command::SetAutomationPoints { .. } => labels::SET_AUTOMATION,
        Command::DeleteAutomation { .. } => labels::DELETE_AUTOMATION,
        Command::CreatePeakController { .. } => labels::CREATE_PEAK_CONTROLLER,
        Command::SetPeakController { .. } => labels::SET_PEAK_CONTROLLER,
        Command::LinkPeakController { .. } => labels::LINK_PEAK_CONTROLLER,
        Command::UnlinkPeakController { .. } => labels::UNLINK_PEAK_CONTROLLER,
        Command::DeletePeakController { .. } => labels::DELETE_PEAK_CONTROLLER,
        Command::CreateInternalController { .. } => labels::CREATE_CONTROLLER,
        Command::SetInternalController { .. } => labels::SET_CONTROLLER,
        Command::LinkInternalController { .. } => labels::LINK_CONTROLLER_TARGET,
        Command::UnlinkInternalController { .. } => labels::UNLINK_CONTROLLER_TARGET,
        Command::DeleteInternalController { .. } => labels::DELETE_CONTROLLER,
        Command::SetSwing { .. } => labels::SET_SWING,
        Command::SetMpe { .. } => labels::SET_MPE,
        Command::CloneChannel { .. } => labels::CLONE_CHANNEL,
        Command::MoveChannel { .. } => labels::MOVE_CHANNEL,
        Command::FillSteps { .. } => labels::FILL_STEPS,
        Command::TransformSteps { .. } => labels::TRANSFORM_STEPS,
        Command::RenameChannelGroup { .. } => labels::RENAME_CHANNEL_GROUP,
        Command::AssignFreeMixerTrack { .. } => labels::ASSIGN_FREE_MIXER_TRACK,
        Command::ImportMidi { .. } => labels::IMPORT_MIDI,
        Command::LinkController { .. } => labels::LINK_CONTROLLER,
        Command::UnlinkController { .. } => labels::UNLINK_CONTROLLER,
        Command::LoadSlicerLoop { .. } => labels::LOAD_SLICER_LOOP,
        Command::LoadDrumPad { .. } => labels::LOAD_DRUM_PAD,
        Command::LoadGrainSample { .. } => labels::LOAD_GRAIN_SAMPLE,
        Command::DumpSlices { .. } => labels::DUMP_SLICES,
        Command::ReplaceSample { .. } => labels::REPLACE_SAMPLE,
        Command::ChopPattern(_) => labels::CHOP_PATTERN,
        Command::SelectTake { .. } => labels::SELECT_TAKE,
    }
}
