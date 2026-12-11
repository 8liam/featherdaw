//! One tool per project command: song, channels, patterns, playlist, mixer,
//! effects and automation.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_control::{CatalogQuery, Command, ProcessorKindSpec, ProcessorOwner, RequestPayload};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};
use crate::config::EDIT_CONVENTIONS;
use crate::error::ToolError;

const BUILD: &[VariantSpec] = &[
    (
        "set_tempo",
        "set_tempo",
        "Set the song tempo in beats per minute.",
        Effect::Edit,
    ),
    (
        "set_time_signature",
        "set_time_signature",
        "Set beats per bar and the beat unit.",
        Effect::Edit,
    ),
    (
        "add_sampler_channel",
        "add_sampler_channel",
        "Add a channel that plays an audio file from the user's library. The path must come from \
         search_samples or browse_library. Returns the new channel id.",
        Effect::Edit,
    ),
    (
        "add_instrument_channel",
        "add_instrument_channel",
        "Add a channel played by a built-in instrument; ids come from list_processors.",
        Effect::Edit,
    ),
    (
        "set_channel",
        "set_channel",
        "Change one channel setting: name, color, volume, pan, muted, mixer_track, sample or root_key.",
        Effect::Edit,
    ),
    (
        "delete_channel",
        "delete_channel",
        "Delete a channel with its notes and audio clips.",
        Effect::Destructive,
    ),
    (
        "create_pattern",
        "create_pattern",
        "Create an empty pattern. Give length_steps (16 per 4/4 bar) for a fixed length and index \
         to insert it before an existing pattern instead of at the end. Returns the pattern id.",
        Effect::Edit,
    ),
    (
        "move_pattern",
        "move_pattern",
        "Move a pattern to another position in the pattern list; 0 is first.",
        Effect::Edit,
    ),
    (
        "set_pattern",
        "set_pattern",
        "Rename, recolor or set the length of a pattern.",
        Effect::Edit,
    ),
    (
        "delete_pattern",
        "delete_pattern",
        "Delete a pattern with its playlist clips.",
        Effect::Destructive,
    ),
    (
        "set_steps",
        "set_steps",
        "Turn step-sequencer steps on or off for one channel from step 0. A step is a one-step \
         note at the channel's root key. For per-step velocities use write_drum_groove or write_notes.",
        Effect::Edit,
    ),
    (
        "write_notes",
        "write_notes",
        "Write piano-roll notes for one channel in a pattern. The notes array of chord_progression, \
         voice_chords, bassline, arpeggio, motif and drum_groove lanes can be passed unchanged. \
         mode replace_lane clears the lane first.",
        Effect::Edit,
    ),
    (
        "clear_notes",
        "clear_notes",
        "Delete all notes of a channel in a pattern, a tick range, or notes by id.",
        Effect::Destructive,
    ),
    (
        "add_playlist_track",
        "add_playlist_track",
        "Add a playlist track at the bottom.",
        Effect::Edit,
    ),
    (
        "set_playlist_track",
        "set_playlist_track",
        "Rename, recolor or mute a playlist track.",
        Effect::Edit,
    ),
    (
        "place_pattern_clips",
        "place_pattern_clips",
        "Place pattern clips in the playlist, many per call. Track ids come from project_snapshot.",
        Effect::Edit,
    ),
    (
        "place_audio_clip",
        "place_audio_clip",
        "Place a library audio file in the playlist as an audio clip; length defaults to the whole file.",
        Effect::Edit,
    ),
    (
        "move_clips",
        "move_clips",
        "Move clips in time or to other tracks.",
        Effect::Edit,
    ),
    (
        "delete_clips",
        "delete_clips",
        "Delete playlist clips.",
        Effect::Destructive,
    ),
];

const MIX: &[VariantSpec] = &[
    (
        "set_mixer_track",
        "set_mixer_track",
        "Change one mixer track setting: name, color, volume (0 to 2), pan, muted, solo, route_to, \
         phase_inverted, swap_stereo, stereo_separation (-1 mono to 1 wide) or effects_bypassed \
         (FX master switch).",
        Effect::Edit,
    ),
    (
        "set_mixer_send",
        "set_mixer_send",
        "Set a post-fader send from one mixer track to another; level 0 removes it.",
        Effect::Edit,
    ),
    (
        "add_effect",
        "add_effect",
        "Add an effect (id from list_processors) to a mixer track's chain. Returns the slot id.",
        Effect::Edit,
    ),
    (
        "remove_effect",
        "remove_effect",
        "Remove an effect slot.",
        Effect::Destructive,
    ),
    (
        "set_effect",
        "set_effect",
        "Enable or bypass an effect slot, set its wet mix, or rename it (empty name restores the \
         processor's name).",
        Effect::Edit,
    ),
    (
        "move_effect",
        "move_effect",
        "Move an effect slot to another position in its track's chain.",
        Effect::Edit,
    ),
    (
        "replace_effect",
        "replace_effect",
        "Swap an effect slot's processor (id from list_processors), keeping its position, mix and \
         enabled state. The new processor starts from its defaults.",
        Effect::Destructive,
    ),
    (
        "unmute_all_mixer_tracks",
        "unmute_all_mixer_tracks",
        "Unmute every mixer track and end every solo.",
        Effect::Edit,
    ),
    (
        "set_processor_param",
        "set_processor_param",
        "Set an instrument or effect parameter in its plain units; ids and ranges come from get_processor_params.",
        Effect::Edit,
    ),
    (
        "create_automation",
        "create_automation",
        "Create an automation envelope (values are knob positions 0 to 1) for a channel, mixer \
         track, processor parameter or the tempo, and optionally place its clip.",
        Effect::Edit,
    ),
    (
        "set_automation_points",
        "set_automation_points",
        "Replace the points of an automation envelope.",
        Effect::Edit,
    ),
    (
        "delete_automation",
        "delete_automation",
        "Delete an automation envelope with its clips.",
        Effect::Destructive,
    ),
];

/// Arguments of `list_processors`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProcessorsArgs {
    /// Only instruments or only effects; omit for both.
    #[serde(default)]
    pub kind: Option<ProcessorKindSpec>,
}

/// Arguments of `get_processor_params`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessorParamsArgs {
    /// A processor id, for its parameters at their defaults.
    #[serde(default)]
    pub processor: Option<String>,
    /// An instrument channel or effect slot, for its current values.
    #[serde(default)]
    pub owner: Option<ProcessorOwner>,
}

fn catalog(registry: &mut ToolRegistry) {
    registry.add::<ListProcessorsArgs, _>(
        "list_processors",
        "Built-in instruments and effects that can be added, with their ids. Headless renders use \
         built-ins only; hosted plugins play silent there.",
        Effect::Read,
        |studio, args| {
            let payload = RequestPayload::Catalog(CatalogQuery::Processors { kind: args.kind });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<ProcessorParamsArgs, _>(
        "get_processor_params",
        "Parameter ids, ranges and values of a processor kind (give processor) or of an existing \
         instrument channel or effect slot (give owner).",
        Effect::Read,
        |studio, args| {
            let read = match (args.processor, args.owner) {
                (Some(processor), None) => CatalogQuery::ProcessorParams { processor },
                (None, Some(owner)) => CatalogQuery::OwnerParams { owner },
                _ => {
                    return Err(ToolError::Arguments(
                        "give exactly one of processor or owner".into(),
                    ));
                }
            };
            Ok(serde_json::to_value(
                studio.request(RequestPayload::Catalog(read))?,
            )?)
        },
    );
}

/// Registers the command tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<Command>(
        registry,
        "op",
        BUILD,
        EDIT_CONVENTIONS,
        RequestPayload::Command,
    );
    add_variants::<Command>(
        registry,
        "op",
        MIX,
        EDIT_CONVENTIONS,
        RequestPayload::Command,
    );
    catalog(registry);
}
