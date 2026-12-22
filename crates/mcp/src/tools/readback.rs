//! Readback: after an edit, the tool result gains a `state` key with the
//! resulting state of what the command changed, so the client needs no
//! follow-up query. It is read with the same queries a client would send,
//! so it is the same in live and headless mode.
//!
//! A failed readback never fails the tool: the edit is already applied and a
//! retry would apply it twice. The result then carries `state: null` and a
//! `state_error` message instead.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};
use studio_control::{
    CatalogQuery, ChannelSummary, ClipSummary, Command, LiveCommand, MixerSummary, ProcessorOwner,
    Query, RequestPayload, Response, Snapshot,
};
use studio_core::{ChannelId, ClipId, MixerTrackIndex, PatternId};

use crate::backend::Studio;
use crate::config::{STATE_ERROR_KEY, STATE_KEY};
use crate::error::ToolError;

/// What has to be read before the command runs, because the command
/// removes the item that leads to it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Prepared {
    /// Mixer track that holds the effect slot a `remove_effect` removes.
    effect_track: Option<MixerTrackIndex>,
}

/// Reads what `command` needs before it runs. Failures only cost the
/// readback, never the edit.
pub fn prepare(studio: &mut Studio, command: &Command) -> Prepared {
    let Command::RemoveEffect { slot } = command else {
        return Prepared::default();
    };
    let effect_track = snapshot(studio).ok().and_then(|snapshot| {
        snapshot
            .mixer
            .iter()
            .find(|track| track.effects.iter().any(|effect| effect.slot == *slot))
            .map(|track: &MixerSummary| track.index)
    });
    Prepared { effect_track }
}

/// Whether a live command changes what the app shows in a way `describe_ui`
/// reports at once. Transport commands are left out: the engine reports
/// play state and playhead only at its next poll.
pub fn shows_ui(command: &LiveCommand) -> bool {
    matches!(
        command,
        LiveCommand::SetPlayMode { .. }
            | LiveCommand::SelectPattern { .. }
            | LiveCommand::ShowPanel { .. }
            | LiveCommand::SelectChannel { .. }
            | LiveCommand::OpenPianoRoll { .. }
            | LiveCommand::EditPattern { .. }
            | LiveCommand::SetTheme { .. }
            | LiveCommand::ReloadPlugin { .. }
            | LiveCommand::SetSandboxDefault { .. }
    )
}

/// Adds the app's `describe_ui` view as `state` after a navigation command.
pub fn attach_ui(studio: &mut Studio, command: &LiveCommand, result: &mut Value) {
    debug_assert!(shows_ui(command));
    let Value::Object(object) = result else {
        return;
    };
    let read = match studio.request(RequestPayload::Live(LiveCommand::DescribeUi)) {
        Ok(Response::Ui(ui)) => to_value(&ui),
        Ok(other) => unexpected(&other),
        Err(error) => Err(error),
    };
    match read {
        Ok(state) => {
            object.insert(STATE_KEY.into(), state);
        }
        Err(error) => {
            tracing::warn!(%error, "ui readback failed after a navigation command");
            failed(object, &error);
        }
    }
}

/// Adds the `state` key to the result of a session request that left a
/// sliced channel, a pattern of notes or an audio clip.
pub fn attach_audio(studio: &mut Studio, response: &Response, result: &mut Value) {
    let Value::Object(object) = result else {
        return;
    };
    let read = match response {
        Response::AudioChopped { channel, .. } => {
            snapshot(studio).and_then(|snapshot| channel_state(&snapshot, *channel))
        }
        Response::AudioToMidi { pattern, .. } => {
            snapshot(studio).and_then(|snapshot| pattern_state(&snapshot, *pattern))
        }
        Response::Resampled {
            clip: Some(clip), ..
        } => {
            snapshot(studio).and_then(|snapshot| clips_state(&snapshot, std::slice::from_ref(clip)))
        }
        _ => return,
    };
    match read {
        Ok(state) => {
            object.insert(STATE_KEY.into(), state);
        }
        Err(error) => {
            tracing::warn!(%error, "readback failed after an applied edit");
            failed(object, &error);
        }
    }
}

/// Adds the `state` key to `result`, the serialized response of `command`.
pub fn attach(
    studio: &mut Studio,
    command: &Command,
    prepared: Prepared,
    response: &Response,
    result: &mut Value,
) {
    let Value::Object(object) = result else {
        return;
    };
    match state(studio, command, prepared, response) {
        Ok(Some(state)) => {
            object.insert(STATE_KEY.into(), state);
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(%error, "readback failed after an applied edit");
            failed(object, &error);
        }
    }
}

fn failed(object: &mut Map<String, Value>, error: &ToolError) {
    object.insert(STATE_KEY.into(), Value::Null);
    object.insert(
        STATE_ERROR_KEY.into(),
        Value::String(format!(
            "the edit was applied, but reading back its state failed: {error}"
        )),
    );
}

/// The state view of one command, or `None` when there is nothing left to
/// show (deletes) or the command is not known to readback.
fn state(
    studio: &mut Studio,
    command: &Command,
    prepared: Prepared,
    response: &Response,
) -> Result<Option<Value>, ToolError> {
    let value = match (command, response) {
        (
            Command::SetTempo { .. }
            | Command::SetTimeSignature { .. }
            | Command::SetSwing { .. }
            | Command::SetMpe { .. },
            _,
        ) => match studio.request(RequestPayload::Query(Query::Info))? {
            Response::Info(info) => to_value(&info)?,
            other => return unexpected(&other),
        },
        (_, Response::ChannelAdded { channel, .. })
        | (
            Command::SetChannel { channel, .. }
            | Command::SetPluginSandbox {
                owner: ProcessorOwner::Channel { channel },
                ..
            },
            _,
        )
        | (Command::AssignFreeMixerTrack { channel }, _)
        | (Command::LoadSlicerLoop { channel, .. }, _)
        | (Command::LoadDrumPad { channel, .. }, _)
        | (Command::LoadGrainSample { channel, .. }, _) => {
            channel_state(&snapshot(studio)?, *channel)?
        }
        (Command::RenameChannelGroup { .. }, _) => {
            let mut groups: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for summary in snapshot(studio)?.channels {
                if let Some(group) = summary.group {
                    groups.entry(group).or_default().push(summary.id.0);
                }
            }
            json!({"groups": groups})
        }
        (Command::MoveChannel { .. }, _) => {
            let snapshot = snapshot(studio)?;
            let order: Vec<u32> = snapshot
                .channels
                .iter()
                .map(|summary| summary.id.0)
                .collect();
            json!({"channels": order})
        }
        (_, Response::PatternCreated { pattern }) | (Command::SetPattern { pattern, .. }, _) => {
            pattern_state(&snapshot(studio)?, *pattern)?
        }
        (
            Command::SetSteps {
                pattern, channel, ..
            }
            | Command::WriteNotes {
                pattern, channel, ..
            }
            | Command::ClearNotes {
                pattern, channel, ..
            }
            | Command::TransformNotes {
                pattern, channel, ..
            }
            | Command::FillSteps {
                pattern, channel, ..
            }
            | Command::TransformSteps {
                pattern, channel, ..
            }
            | Command::DumpSlices {
                pattern, channel, ..
            },
            _,
        ) => lane_state(&snapshot(studio)?, *pattern, *channel)?,
        (Command::ChopPattern(spec), Response::ChopsWritten { pattern, .. }) => {
            lane_state(&snapshot(studio)?, *pattern, spec.channel)?
        }
        (_, Response::TrackAdded { track }) | (Command::SetPlaylistTrack { track, .. }, _) => {
            let snapshot = snapshot(studio)?;
            let summary = snapshot.tracks.iter().find(|summary| summary.id == *track);
            to_value(&summary)?
        }
        (_, Response::ClipsPlaced { clips }) => clips_state(&snapshot(studio)?, clips)?,
        (_, Response::AudioClipPlaced { clip, .. }) => {
            clips_state(&snapshot(studio)?, std::slice::from_ref(clip))?
        }
        (_, Response::AudioClipSet { clip }) => to_value(clip)?,
        (Command::SetLaunchSlot { .. } | Command::SetPerformanceMode { .. }, _) => {
            json!({"performance": snapshot(studio)?.performance})
        }
        (Command::MoveClips { moves }, _) => {
            let ids: Vec<ClipId> = moves.iter().map(|change| change.clip).collect();
            clips_state(&snapshot(studio)?, &ids)?
        }
        (Command::SetClipsMuted { clips, .. }, _) => clips_state(&snapshot(studio)?, clips)?,
        (Command::SetClipSource { clip, .. }, _) => {
            clips_state(&snapshot(studio)?, std::slice::from_ref(clip))?
        }
        (Command::ResizeClips { resizes }, _) => {
            let ids: Vec<ClipId> = resizes.iter().map(|change| change.clip).collect();
            clips_state(&snapshot(studio)?, &ids)?
        }
        (
            Command::SetMixerTrack { track, .. }
            | Command::SetMixerSend { track, .. }
            | Command::AddEffect { track, .. },
            _,
        ) => mixer_state(studio, *track)?,
        (Command::RemoveEffect { .. }, _) => match prepared.effect_track {
            Some(track) => mixer_state(studio, track)?,
            None => return Ok(None),
        },
        (Command::MovePattern { .. }, _) => {
            let snapshot = snapshot(studio)?;
            let order: Vec<u32> = snapshot
                .patterns
                .iter()
                .map(|summary| summary.id.0)
                .collect();
            json!({"patterns": order})
        }
        (Command::MoveEffect { slot, .. } | Command::ReplaceEffect { slot, .. }, _) => {
            let track = snapshot(studio)?
                .mixer
                .iter()
                .find(|track| track.effects.iter().any(|effect| effect.slot == *slot))
                .map(|track| track.index);
            match track {
                Some(track) => mixer_state(studio, track)?,
                None => return Ok(None),
            }
        }
        (
            Command::SetEffect { slot, .. }
            | Command::SetPluginSandbox {
                owner: ProcessorOwner::Effect { slot },
                ..
            },
            _,
        ) => {
            let snapshot = snapshot(studio)?;
            let effect = snapshot
                .mixer
                .iter()
                .flat_map(|track| {
                    track
                        .effects
                        .iter()
                        .map(move |effect| (track.index, effect))
                })
                .find(|(_, effect)| effect.slot == *slot);
            match effect {
                Some((track, effect)) => json!({"mixer_track": track.0, "effect": effect}),
                None => return Ok(None),
            }
        }
        (Command::LoadPreset { owner, .. } | Command::RandomizeProcessor { owner, .. }, _) => {
            let read = CatalogQuery::OwnerParams { owner: *owner };
            match studio.request(RequestPayload::Catalog(read))? {
                Response::Params { params } => json!({"owner": owner, "params": params}),
                other => return unexpected(&other),
            }
        }
        (Command::SetEffectImpulse { slot, .. } | Command::SetStutterPattern { slot, .. }, _) => {
            let owner = ProcessorOwner::Effect { slot: *slot };
            let read = CatalogQuery::OwnerParams { owner };
            match studio.request(RequestPayload::Catalog(read))? {
                Response::Params { params } => json!({"owner": owner, "params": params}),
                other => return unexpected(&other),
            }
        }
        (Command::EditChain { owner, .. }, _) => {
            let read = CatalogQuery::Chain { owner: *owner };
            match studio.request(RequestPayload::Catalog(read))? {
                Response::Chain(chain) => json!({"owner": owner, "chain": chain}),
                other => return unexpected(&other),
            }
        }
        (Command::SetProcessorParam { owner, param, .. }, _) => {
            let read = CatalogQuery::OwnerParams { owner: *owner };
            match studio.request(RequestPayload::Catalog(read))? {
                Response::Params { params } => {
                    let view = params.iter().find(|view| view.id == *param);
                    json!({"owner": owner, "param": view})
                }
                other => return unexpected(&other),
            }
        }
        (_, Response::AutomationCreated { automation, clip }) => {
            let snapshot = snapshot(studio)?;
            let summary = snapshot
                .automation
                .iter()
                .find(|summary| summary.id == *automation);
            let clip = clip.and_then(|clip| find_clip(&snapshot, clip));
            json!({"automation": summary, "clip": clip})
        }
        (Command::SetAutomationPoints { automation, .. }, _) => {
            let snapshot = snapshot(studio)?;
            let summary = snapshot
                .automation
                .iter()
                .find(|summary| summary.id == *automation);
            json!({"automation": summary})
        }
        (
            _,
            Response::PeakControllerCreated { controller }
            | Response::ControllerCreated { controller },
        )
        | (
            Command::SetPeakController { controller, .. }
            | Command::LinkPeakController { controller, .. }
            | Command::UnlinkPeakController { controller, .. }
            | Command::SetInternalController { controller, .. }
            | Command::LinkInternalController { controller, .. }
            | Command::UnlinkInternalController { controller, .. },
            _,
        ) => {
            let snapshot = snapshot(studio)?;
            let view = snapshot
                .controllers
                .iter()
                .find(|view| view.id == *controller);
            json!({"controller": view})
        }
        // Deletes leave nothing to show, and commands added later fall
        // through until they get a readback here.
        _ => return Ok(None),
    };
    Ok(Some(value))
}

fn to_value<T: Serialize>(value: &T) -> Result<Value, ToolError> {
    Ok(serde_json::to_value(value)?)
}

fn unexpected<T>(response: &Response) -> Result<T, ToolError> {
    Err(ToolError::Unexpected(format!("{response:?}")))
}

fn snapshot(studio: &mut Studio) -> Result<Snapshot, ToolError> {
    match studio.request(RequestPayload::Query(Query::Snapshot))? {
        Response::Snapshot(snapshot) => Ok(snapshot),
        other => unexpected(&other),
    }
}

fn channel_state(snapshot: &Snapshot, channel: ChannelId) -> Result<Value, ToolError> {
    let summary: Option<&ChannelSummary> = snapshot
        .channels
        .iter()
        .find(|summary| summary.id == channel);
    to_value(&summary)
}

fn pattern_state(snapshot: &Snapshot, pattern: PatternId) -> Result<Value, ToolError> {
    let summary = snapshot
        .patterns
        .iter()
        .find(|summary| summary.id == pattern);
    to_value(&summary)
}

/// The pattern's id and length plus the one lane the command touched;
/// `lane` is null when the lane has no notes left.
fn lane_state(
    snapshot: &Snapshot,
    pattern: PatternId,
    channel: ChannelId,
) -> Result<Value, ToolError> {
    let Some(summary) = snapshot
        .patterns
        .iter()
        .find(|summary| summary.id == pattern)
    else {
        return Ok(Value::Null);
    };
    let lane = summary.lanes.iter().find(|lane| lane.channel == channel);
    Ok(json!({"pattern": summary.id.0, "length": summary.length.0, "lane": lane}))
}

fn find_clip(snapshot: &Snapshot, clip: ClipId) -> Option<&ClipSummary> {
    snapshot.clips.iter().find(|summary| summary.id == clip)
}

fn clips_state(snapshot: &Snapshot, clips: &[ClipId]) -> Result<Value, ToolError> {
    let found: Vec<&ClipSummary> = clips
        .iter()
        .filter_map(|clip| find_clip(snapshot, *clip))
        .collect();
    Ok(json!({"clips": found}))
}

fn mixer_state(studio: &mut Studio, track: MixerTrackIndex) -> Result<Value, ToolError> {
    match studio.request(RequestPayload::Query(Query::MixerTrack { track }))? {
        Response::MixerTrack(detail) => to_value(&detail),
        other => unexpected(&other),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::failed;
    use crate::config::{STATE_ERROR_KEY, STATE_KEY};
    use crate::error::ToolError;

    #[test]
    fn a_failed_readback_reports_null_state_and_says_the_edit_applied() {
        let mut object = Map::new();
        failed(&mut object, &ToolError::Unexpected("boom".into()));
        assert_eq!(object.get(STATE_KEY), Some(&Value::Null));
        let message = object
            .get(STATE_ERROR_KEY)
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(message.contains("the edit was applied"), "{message}");
        assert!(message.contains("boom"), "{message}");
    }
}
