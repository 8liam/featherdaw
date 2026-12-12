//! Bulk helpers: write a whole drum groove, arrange sections from a plan,
//! apply a batch of commands. Each is one undo step.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_compose::{DrumLane, Element, Genre, build_groove, groove_notes};
use studio_control::{
    ChannelSource, Command, NoteSpec, PatternClipSpec, Query, RequestPayload, Response, Snapshot,
    WriteMode,
};
use studio_core::{ChannelId, PatternId, PlaylistTrackId, Tick};

use super::compose::GrooveStyleArgs;
use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{
    ARRANGE_MAX_CLIPS, ARRANGE_UNDO_LABEL, DEFAULT_GROOVE_STEPS, DEFAULT_STEP_KEY,
    EDIT_CONVENTIONS, GROOVE_UNDO_LABEL,
};
use crate::error::ToolError;

/// Which channel plays a drum lane.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LaneChannel {
    /// Drum voice from the groove.
    pub lane: DrumLane,
    /// Sampler channel id that plays it.
    pub channel: u32,
}

/// Arguments of `write_drum_groove`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteGrooveArgs {
    /// Pattern id to write into.
    pub pattern: u32,
    /// Genre whose drum pattern to use.
    pub genre: Genre,
    /// Length in steps; 16 is one 4/4 bar.
    #[serde(default)]
    pub steps: Option<u32>,
    /// Channel per drum lane. Lanes without a channel are skipped.
    pub channels: Vec<LaneChannel>,
    #[serde(flatten)]
    pub style: GrooveStyleArgs,
}

/// One section to fill. A `song_plan` section can be passed unchanged.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SectionArg {
    /// Start in ticks.
    pub start: u64,
    /// Length in ticks.
    pub length: u64,
    /// Elements that play here. Empty or omitted means every part.
    #[serde(default)]
    pub elements: Vec<Element>,
}

/// The pattern and track that play an element.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartArg {
    /// Song element such as drums, bass, chords.
    pub element: Element,
    /// Pattern id that plays it.
    pub pattern: u32,
    /// Playlist track id to place its clips on.
    pub track: u32,
}

/// Arguments of `arrange_sections`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrangeArgs {
    /// Sections in order, such as the sections of song_plan.
    pub sections: Vec<SectionArg>,
    /// Which pattern and track play each element.
    pub parts: Vec<PartArg>,
    /// Also set the tempo, in the same undo step.
    #[serde(default)]
    pub tempo: Option<f64>,
}

/// Arguments of `apply_batch`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BatchArgs {
    /// Undo label.
    #[serde(default)]
    pub label: Option<String>,
    /// Commands in order. Each is an object with "op" set to a command tool name
    /// (set_tempo, write_notes, set_mixer_track...) plus that tool's arguments.
    pub commands: Vec<Command>,
}

fn snapshot(studio: &mut Studio) -> Result<Snapshot, ToolError> {
    match studio.request(RequestPayload::Query(Query::Snapshot))? {
        Response::Snapshot(snapshot) => Ok(snapshot),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

fn root_key(snapshot: &Snapshot, channel: ChannelId) -> Result<u8, ToolError> {
    let summary = snapshot
        .channels
        .iter()
        .find(|summary| summary.id == channel)
        .ok_or_else(|| ToolError::Arguments(format!("no channel {}", channel.0)))?;
    Ok(match summary.source {
        ChannelSource::Sampler { root_key, .. } => root_key,
        _ => DEFAULT_STEP_KEY,
    })
}

fn batch(studio: &mut Studio, label: &str, commands: Vec<Command>) -> Result<Response, ToolError> {
    studio.request(RequestPayload::Batch {
        label: Some(label.to_owned()),
        commands,
    })
}

fn write_groove(studio: &mut Studio, args: WriteGrooveArgs) -> ToolResult {
    let mut request = args
        .style
        .request(args.genre, args.steps.unwrap_or(DEFAULT_GROOVE_STEPS));
    // A mapped crash channel asks for crashes even without the flag.
    request.crash |= args
        .channels
        .iter()
        .any(|target| target.lane == DrumLane::Crash);
    let groove = build_groove(&request)?;
    let lane_notes = groove_notes(&groove, args.style.humanize, args.style.seed);
    let snapshot = snapshot(studio)?;
    let mut commands = Vec::new();
    let mut written = Vec::new();
    for target in &args.channels {
        let Some((_, notes)) = lane_notes.iter().find(|(lane, _)| *lane == target.lane) else {
            continue;
        };
        let channel = ChannelId(target.channel);
        let key = root_key(&snapshot, channel)?;
        written.push(json!({"lane": target.lane, "channel": target.channel, "notes": notes.len()}));
        commands.push(Command::WriteNotes {
            pattern: PatternId(args.pattern),
            channel,
            notes: notes
                .iter()
                .map(|note| NoteSpec {
                    start: note.start,
                    length: note.length,
                    key,
                    velocity: Some(note.velocity),
                    pan: None,
                    ..Default::default()
                })
                .collect(),
            mode: WriteMode::ReplaceLane,
        });
    }
    if commands.is_empty() {
        return Err(ToolError::Arguments(format!(
            "none of the given lanes play in {:?}; its lanes are {:?}",
            groove.genre,
            groove
                .lanes
                .iter()
                .map(|lane| lane.lane)
                .collect::<Vec<_>>()
        )));
    }
    batch(studio, GROOVE_UNDO_LABEL, commands)?;
    Ok(json!({
        "genre": groove.genre,
        "steps": groove.steps,
        "swing": groove.swing,
        "variant": groove.variant,
        "fill_bars": groove.fill_bars,
        "written": written,
    }))
}

fn arrange(studio: &mut Studio, args: ArrangeArgs) -> ToolResult {
    let snapshot = snapshot(studio)?;
    let bar = snapshot.info.ticks_per_bar.0.max(1);
    let mut clips = Vec::new();
    for section in &args.sections {
        let end = section.start.saturating_add(section.length);
        for part in &args.parts {
            if !section.elements.is_empty() && !section.elements.contains(&part.element) {
                continue;
            }
            let pattern = PatternId(part.pattern);
            let length = snapshot
                .patterns
                .iter()
                .find(|summary| summary.id == pattern)
                .ok_or_else(|| ToolError::Arguments(format!("no pattern {}", part.pattern)))?
                .length
                .0;
            let length = if length == 0 { bar } else { length };
            let mut start = section.start;
            while start < end {
                if clips.len() >= ARRANGE_MAX_CLIPS {
                    return Err(ToolError::Arguments(format!(
                        "the sections would place more than {ARRANGE_MAX_CLIPS} clips; \
                         shorten them or use longer patterns"
                    )));
                }
                clips.push(PatternClipSpec {
                    track: PlaylistTrackId(part.track),
                    pattern,
                    start: Tick(start),
                    length: Some(Tick(length.min(end - start))),
                });
                let Some(next) = start.checked_add(length) else {
                    break;
                };
                start = next;
            }
        }
    }
    if clips.is_empty() {
        return Err(ToolError::Arguments(
            "no clips to place: no part matches any section's elements".into(),
        ));
    }
    let count = clips.len();
    let mut commands = Vec::new();
    if let Some(bpm) = args.tempo {
        commands.push(Command::SetTempo { bpm });
    }
    commands.push(Command::PlacePatternClips { clips });
    let response = batch(studio, ARRANGE_UNDO_LABEL, commands)?;
    Ok(json!({"clips_placed": count, "result": response}))
}

/// Registers the bulk tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<WriteGrooveArgs, _>(
        "write_drum_groove",
        format!(
            "Write a genre's whole drum groove into a pattern in one step: each lane (kick, snare, \
             clap, closed_hat, open_hat, perc, crash) goes to its sampler channel at that \
             channel's root key, replacing the lane's notes. Same options as drum_groove: \
             accents, ghosts, hat rolls, fills every 4th/8th bar, crash, swing, seed, variant, \
             subtle humanize and a probability grid from a reference.{EDIT_CONVENTIONS}"
        ),
        Effect::Edit,
        write_groove,
    );
    registry.add::<ArrangeArgs, _>(
        "arrange_sections",
        format!(
            "Place pattern clips for a whole arrangement in one step. For each section (start and \
             length in ticks, such as song_plan sections) and each part whose element plays there, \
             the part's pattern repeats across the section on the part's track.{EDIT_CONVENTIONS}"
        ),
        Effect::Edit,
        arrange,
    );
    registry.add::<BatchArgs, _>(
        "apply_batch",
        format!(
            "Apply several commands in order as one undo step, all or nothing. Each command is \
             {{\"op\": <command tool name>, ...that tool's arguments}}. Commands cannot use ids \
             created earlier in the same batch: create channels and patterns first.{EDIT_CONVENTIONS}"
        ),
        Effect::Edit,
        |studio, args| {
            let payload = RequestPayload::Batch {
                label: args.label,
                commands: args.commands,
            };
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
}
