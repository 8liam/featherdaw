//! Turns "id not found" errors into messages that name the valid ids, so a
//! client can correct the call without another query.

use std::fmt::Write;

use studio_core::{EditError, ProcessorKey, Project};

use crate::apply::owner_config;
use crate::config::{NEARBY_IDS_SHOWN, SNAPSHOT_TOOL};
use crate::error::{ControlError, Invalid};

/// Adds the valid ids to a not-found error from `project`. Other errors pass
/// through unchanged.
pub fn explain(project: &Project, error: ControlError) -> ControlError {
    let ControlError::Edit(edit) = &error else {
        return error;
    };
    let (kind, id, hint) = match *edit {
        EditError::ChannelNotFound(id) => (
            "channel",
            u64::from(id.0),
            nearby(
                "channel",
                u64::from(id.0),
                project.channels.iter().map(|c| u64::from(c.id.0)),
            ),
        ),
        EditError::PatternNotFound(id) => (
            "pattern",
            u64::from(id.0),
            nearby(
                "pattern",
                u64::from(id.0),
                project.patterns.iter().map(|p| u64::from(p.id.0)),
            ),
        ),
        EditError::TrackNotFound(id) => (
            "playlist track",
            u64::from(id.0),
            nearby(
                "playlist track",
                u64::from(id.0),
                project.playlist.tracks.iter().map(|t| u64::from(t.id.0)),
            ),
        ),
        EditError::ClipNotFound(id) => (
            "clip",
            id.0,
            nearby("clip", id.0, project.playlist.clips.iter().map(|c| c.id.0)),
        ),
        EditError::AutomationNotFound(id) => (
            "automation",
            u64::from(id.0),
            nearby(
                "automation",
                u64::from(id.0),
                project.automation.iter().map(|a| u64::from(a.id.0)),
            ),
        ),
        EditError::ControllerNotFound(id) => (
            "controller",
            u64::from(id.0),
            nearby(
                "controller",
                u64::from(id.0),
                project.controllers.iter().map(|c| u64::from(c.id.0)),
            ),
        ),
        EditError::EffectNotFound(id) => (
            "effect slot",
            id.0,
            nearby("effect slot", id.0, effect_slots(project)),
        ),
        EditError::NoteNotFound(id) => (
            "note",
            id.0,
            "note ids of a lane come from get_pattern".to_owned(),
        ),
        EditError::MixerTrackOutOfRange(index) => {
            ("mixer track", u64::from(index.0), mixer_range(project))
        }
        EditError::NoProcessor(key) => return processor_owner(project, key),
        _ => return error,
    };
    ControlError::NotFound { kind, id, hint }
}

fn effect_slots(project: &Project) -> impl Iterator<Item = u64> + '_ {
    project
        .mixer
        .tracks
        .iter()
        .flat_map(|track| track.effects.iter().map(|slot| slot.id.0))
}

fn mixer_range(project: &Project) -> String {
    match project.mixer.tracks.len().checked_sub(1) {
        Some(0) | None => "only mixer track 0 (master) exists".to_owned(),
        Some(last) => format!("valid mixer tracks: 0 (master) to {last}"),
    }
}

fn processor_owner(project: &Project, key: ProcessorKey) -> ControlError {
    // Its parameters can be read and set, so it would be in the list below.
    if let ProcessorKey::Channel(id) = key
        && owner_config(project, key).is_some()
    {
        return Invalid::PlainSampler(id.0).into();
    }
    let instruments = project
        .channels
        .iter()
        .filter(|channel| owner_config(project, ProcessorKey::Channel(channel.id)).is_some())
        .map(|channel| u64::from(channel.id.0));
    let (kind, id, hint) = match key {
        ProcessorKey::Channel(id) | ProcessorKey::ChannelNode { channel: id, .. } => (
            "instrument channel",
            u64::from(id.0),
            nearby("instrument channel", u64::from(id.0), instruments),
        ),
        ProcessorKey::Effect(id) | ProcessorKey::EffectNode { slot: id, .. } => (
            "effect slot",
            id.0,
            nearby("effect slot", id.0, effect_slots(project)),
        ),
    };
    ControlError::NotFound { kind, id, hint }
}

/// "valid channel ids: 1, 2, 3", limited to the ids closest to `wanted`.
fn nearby(kind: &str, wanted: u64, ids: impl Iterator<Item = u64>) -> String {
    let mut ids: Vec<u64> = ids.collect();
    if ids.is_empty() {
        return format!("the project has no {kind}s");
    }
    let total = ids.len();
    ids.sort_by_key(|id| id.abs_diff(wanted));
    ids.truncate(NEARBY_IDS_SHOWN);
    ids.sort_unstable();
    let mut text = format!("valid {kind} ids");
    if total > ids.len() {
        let _ = write!(
            text,
            " near {wanted} ({} of {total}; all in {SNAPSHOT_TOOL})",
            ids.len()
        );
    }
    text.push_str(": ");
    let list: Vec<String> = ids.iter().map(u64::to_string).collect();
    text.push_str(&list.join(", "));
    text
}

#[cfg(test)]
mod tests {
    use super::nearby;
    use crate::config::NEARBY_IDS_SHOWN;

    #[test]
    fn nearby_lists_every_id_when_few() {
        assert_eq!(
            nearby("channel", 9, [3, 1, 2].into_iter()),
            "valid channel ids: 1, 2, 3"
        );
        assert_eq!(
            nearby("clip", 9, std::iter::empty()),
            "the project has no clips"
        );
    }

    #[test]
    fn nearby_keeps_the_closest_ids_when_many() {
        let text = nearby("clip", 100, 0..200);
        assert!(text.contains("near 100"), "{text}");
        assert!(text.contains("100, 101"), "{text}");
        assert!(!text.contains(": 0,"), "{text}");
        assert_eq!(text.split(", ").count(), NEARBY_IDS_SHOWN);
    }
}
