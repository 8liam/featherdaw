//! Session, project and history tools.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use studio_control::{Query, RequestPayload, SessionCommand};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};

/// Arguments of `new_project`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewProjectArgs {
    /// Project name.
    #[serde(default)]
    pub name: Option<String>,
    /// Drop unsaved changes instead of refusing; defaults to false.
    #[serde(default)]
    pub discard_unsaved: bool,
}

/// Arguments of `open_project`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenProjectArgs {
    /// Absolute path to an existing .osp file.
    pub path: PathBuf,
}

/// Arguments of `save_project`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveProjectArgs {
    /// Absolute .osp path in an existing folder. Omit to save to the file the
    /// project came from.
    #[serde(default)]
    pub path: Option<PathBuf>,
}

const QUERIES: &[VariantSpec] = &[
    (
        "project_info",
        "info",
        "Tempo, time signature, tick sizes (ppq, ticks_per_step, ticks_per_bar), song length and item counts.",
        Effect::Read,
    ),
    (
        "project_snapshot",
        "snapshot",
        "Compact summary of the whole project: channels (with ids and samples), patterns with their lanes, playlist tracks and clips, used mixer tracks, automation. Read this before editing to learn ids.",
        Effect::Read,
    ),
    (
        "get_pattern",
        "pattern",
        "Every note of one pattern, grouped by channel, with note ids. Note starts are ticks from the \
         pattern start.",
        Effect::Read,
    ),
    (
        "get_mixer_track",
        "mixer_track",
        "One mixer track: level, pan, routing, sends, the channels that feed it and its effect chain with parameter values.",
        Effect::Read,
    ),
    (
        "get_automation",
        "automation",
        "One automation envelope with its target and points.",
        Effect::Read,
    ),
    (
        "pattern_stats",
        "pattern_stats",
        "Groove density, to check a beat is not too busy. Per pattern: hits per bar (mean, min, \
         max), hits that stack on one tick across lanes, and per lane (channel) hits per bar, \
         velocity mean and spread, and the most used steps of the bar. Per song section (marker \
         ranges, or 8-bar blocks without markers): the patterns and audio clips that play, the \
         channels that hit with hits per bar, and drum hits per bar. drum_only counts only lanes \
         whose channel or sample name has a drum word (kick, snare, clap, hat, perc, ...); each \
         lane says whether it counted as a drum. pattern limits the pattern list to one.",
        Effect::Read,
    ),
];

fn session(registry: &mut ToolRegistry) {
    registry.add_plain(
        "connection_status",
        "Whether edits go to the running FeatherDAW app (live) or to a project held by this \
         server (headless), plus the project file, unsaved changes and undo depth. Live mode \
         adds engine health: device, running, sample_rate, last_callback_ms, \
         master_peak_db, xruns (dropouts) and missing_device (chosen output, unplugged). Call \
         first.",
        Effect::Read,
        |studio| Ok(serde_json::to_value(studio.status()?)?),
    );
    registry.add::<NewProjectArgs, _>(
        "new_project",
        "Replace the open project with a new, untitled one from the default template (four \
         channels, one pattern, 16 playlist tracks). With unsaved changes it fails unless \
         discard_unsaved is true, which drops them.",
        Effect::Destructive,
        |studio, args| {
            let payload = RequestPayload::Session(SessionCommand::New {
                name: args.name,
                discard_unsaved: args.discard_unsaved,
            });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<OpenProjectArgs, _>(
        "open_project",
        "Open an .osp project file. Headless mode edits that file; save_project writes it back.",
        Effect::Destructive,
        |studio, args| {
            let payload = RequestPayload::Session(SessionCommand::Open { path: args.path });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<SaveProjectArgs, _>(
        "save_project",
        "Save the project to its file or to a new absolute .osp path.",
        Effect::Edit,
        |studio, args| {
            let payload = RequestPayload::Session(SessionCommand::Save { path: args.path });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add_plain(
        "undo",
        "Undo the last edit. Returns its label, or null when there was nothing to undo.",
        Effect::Edit,
        |studio| {
            let payload = RequestPayload::Session(SessionCommand::Undo);
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add_plain(
        "redo",
        "Redo the last undone edit. Returns its label, or null when there was nothing to redo.",
        Effect::Edit,
        |studio| {
            let payload = RequestPayload::Session(SessionCommand::Redo);
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
}

/// Registers the project tools.
pub fn register(registry: &mut ToolRegistry) {
    session(registry);
    add_variants::<Query>(registry, "query", QUERIES, "", RequestPayload::Query);
}
