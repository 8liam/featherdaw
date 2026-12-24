//! `check_notes`: reads the notes of patterns that play together and points
//! at wrong notes, clashes and lifeless parts.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_compose::{
    ComposedNote, Contour, Glide, Key, Lane, LaneRole, Meter, PitchClass, Rhythm, ScaleKind,
    clashes, contour, guess_key, note_name, overlaps, rhythm,
};
use studio_control::{
    GlideSpec, PatternDetail, PatternStatsView, ProjectInfo, Query, RequestPayload, Response,
};
use studio_core::{PatternId, Tick};
use studio_mixassist::{SoundClass, low_end_by_name};

use super::super::registry::{Effect, ToolRegistry, ToolResult};
use super::config::*;
use super::findings::Findings;
use super::heard::round2;
use super::named;
use super::view_audio::{info, stats};
use crate::backend::Studio;
use crate::error::ToolError;

/// Arguments of `check_notes`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckNotesArgs {
    /// Ids of the patterns that play together, such as the drums, the 808
    /// and the melody of the hook. Shorter ones loop to the longest.
    #[schemars(with = "Vec<u32>")]
    pub patterns: Vec<PatternId>,
    /// The song's key; guessed from the notes when left out.
    #[serde(default)]
    pub key: Option<Key>,
}

/// A lane with where it came from.
struct Read {
    channel: u32,
    name: String,
    lane: Lane,
    rhythm: Rhythm,
    contour: Option<Contour>,
}

fn pattern(studio: &mut Studio, pattern: PatternId) -> Result<PatternDetail, ToolError> {
    match studio.request(RequestPayload::Query(Query::Pattern { pattern }))? {
        Response::Pattern(detail) => Ok(detail),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// What a lane plays, from its channel's name and its notes.
fn role(name: &str, drum: bool, notes: &[ComposedNote]) -> LaneRole {
    let one_key = notes
        .windows(2)
        .all(|pair| matches!(pair, [a, b] if a.key == b.key));
    let low_end = low_end_by_name(name);
    if low_end == Some(SoundClass::Bass) {
        LaneRole::Bass
    } else if drum || low_end.is_some() {
        LaneRole::Drum
    } else if one_key || named(name, &EFFECT_WORDS) {
        LaneRole::Effect
    } else {
        LaneRole::Melodic
    }
}

/// Notes of a lane repeated until `length`.
fn looped(detail: &PatternDetail, lane: usize, length: u64) -> Vec<ComposedNote> {
    let own = detail.length.0.max(1);
    let Some(lane) = detail.lanes.get(lane) else {
        return Vec::new();
    };
    (0..length.div_ceil(own))
        .flat_map(|turn| {
            lane.notes
                .iter()
                .filter(|note| !note.muted)
                .map(move |note| ComposedNote {
                    start: Tick(note.start.0 + turn * own),
                    length: note.length,
                    key: note.key,
                    velocity: note.velocity,
                    glide: match note.glide {
                        GlideSpec::Off => Glide::Off,
                        GlideSpec::Slide => Glide::Slide,
                        GlideSpec::Portamento => Glide::Portamento,
                    },
                })
        })
        .filter(|note| note.start.0 < length)
        .collect()
}

fn read_lanes(patterns: &[PatternDetail], stats: &PatternStatsView, meter: Meter) -> Vec<Read> {
    let mut lanes = Vec::new();
    for detail in patterns {
        for (index, lane) in detail.lanes.iter().enumerate() {
            let known = stats
                .patterns
                .iter()
                .flat_map(|pattern| &pattern.lanes)
                .find(|found| found.channel == lane.channel);
            let name = known.map_or_else(String::new, |found| found.name.clone());
            let notes = looped(detail, index, meter.length);
            if notes.is_empty() {
                continue;
            }
            let role = role(&name, known.is_some_and(|found| found.drum), &notes);
            lanes.push(Read {
                channel: lane.channel.0,
                rhythm: rhythm(&notes, meter),
                contour: matches!(role, LaneRole::Bass | LaneRole::Melodic)
                    .then(|| contour(&notes, meter))
                    .flatten(),
                lane: Lane { role, notes },
                name,
            });
        }
    }
    lanes
}

/// Bar and beat of a tick, both from 1, such as "3.2.5".
fn place(tick: u64, meter: Meter) -> String {
    let beat = (tick % meter.bar) as f32 / meter.beat as f32 + 1.0;
    format!("bar {} beat {}", tick / meter.bar + 1, round2(beat))
}

fn listed(places: &[String]) -> String {
    let shown = places
        .iter()
        .take(PLACES_MAX)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match places.len().saturating_sub(PLACES_MAX) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// Whether a note belongs to `key`. Minor keys also take the raised seventh,
/// which loops lean on.
fn fits(key: Key, note: u8) -> bool {
    let raised = matches!(key.scale, ScaleKind::Minor)
        && PitchClass::of_key(note) == key.root.transposed(-1);
    key.contains(note) || raised
}

fn check_pitch(found: &mut Findings, lanes: &[Read], key: Key, meter: Meter) {
    for read in lanes.iter().filter(|read| read.contour.is_some()) {
        let outside: Vec<String> = read
            .lane
            .notes
            .iter()
            .filter(|note| !fits(key, note.key))
            .map(|note| format!("{} at {}", note_name(note.key), place(note.start.0, meter)))
            .collect();
        if !outside.is_empty() {
            found.check(
                read.name.clone(),
                format!(
                    "outside {} {}: {}",
                    key.root.name(),
                    scale_name(key.scale),
                    listed(&outside)
                ),
                "keep it only if it is a passing or borrowed note you want; else move it a \
                 semitone with edit_notes",
            );
        }
    }
    let plain: Vec<Lane> = lanes.iter().map(|read| read.lane.clone()).collect();
    for clash in clashes(&plain, meter) {
        let name = |index: usize| lanes.get(index).map_or("", |read| read.name.as_str());
        let beats = clash.ticks as f32 / meter.beat as f32;
        let place = place(clash.start, meter);
        let what = format!(
            "{} and {} grind for {:.1} beats at {place}",
            note_name(clash.key_a),
            note_name(clash.key_b),
            beats
        );
        let whose = format!("{} against {}", name(clash.lane_a), name(clash.lane_b));
        let remedy = "wrong note, or tension you want? If wrong, move one to a chord tone or end it \
                      before the other starts";
        found.check(whose, what, remedy);
    }
}

fn scale_name(scale: ScaleKind) -> String {
    json!(scale).as_str().unwrap_or_default().replace('_', " ")
}

fn check_bass(found: &mut Findings, lanes: &[Read], meter: Meter) {
    for read in lanes.iter().filter(|read| read.lane.role == LaneRole::Bass) {
        let overlapping: Vec<String> = overlaps(&read.lane.notes, meter)
            .into_iter()
            .map(|start| place(start, meter))
            .collect();
        if !overlapping.is_empty() {
            found.check(
                read.name.clone(),
                format!("two bass notes sound at once at {}", listed(&overlapping)),
                "end each note where the next starts, or make the channel mono with \
                 set_channel_voice",
            );
        }
        let high = read.contour.as_ref().map_or(0, |contour| contour.range.0);
        if high > BASS_LOW_MAX_KEY {
            found.check(
                read.name.clone(),
                format!(
                    "its lowest note is {}, so nothing holds the low end",
                    note_name(high)
                ),
                "play it an octave down, or check with audition_sounds where the sound lies",
            );
        }
    }
    let count = lanes
        .iter()
        .filter(|read| read.lane.role == LaneRole::Bass)
        .count();
    let melodic = lanes.iter().any(|read| read.lane.role == LaneRole::Melodic);
    let drums = lanes.iter().any(|read| read.lane.role == LaneRole::Drum);
    if count == 0 && melodic && drums {
        found.check(
            "patterns",
            "no bass or 808 lane among these patterns".into(),
            "pass its pattern too, or name the channel 808 or bass",
        );
    }
}

fn check_melody(found: &mut Findings, read: &Read) {
    let Some(contour) = &read.contour else {
        return;
    };
    let single = contour.voices == 1;
    let busy = read.rhythm.onsets_per_bar >= BUSY_ONSETS_PER_BAR;
    if single && contour.longest_run >= RUN_MAX {
        found.check(
            read.name.clone(),
            format!("{} steps in a row go the same way", contour.longest_run),
            "a scale run sounds like an exercise: break it with a repeat, a leap of a third to a \
             sixth, or a rest",
        );
    }
    if single && busy && read.rhythm.off_beat < ON_BEAT_MAX && read.rhythm.lengths <= 2 {
        found.check(
            read.name.clone(),
            "even notes, all on the beat: this is what makes a tune sound like a nursery rhyme"
                .into(),
            "start notes between beats, hold some over the bar line, use three or more lengths",
        );
    }
}

fn check_drums(found: &mut Findings, lanes: &[Read], meter: Meter) {
    let drums = || lanes.iter().filter(|read| read.lane.role == LaneRole::Drum);
    for read in drums() {
        if read.rhythm.onsets_per_bar >= MACHINE_GUN_PER_BAR
            && read.rhythm.velocity_spread < MACHINE_GUN_SPREAD
        {
            found.check(
                read.name.clone(),
                format!(
                    "{:.0} hits a bar at one velocity",
                    read.rhythm.onsets_per_bar
                ),
                "accent the beat and drop the hits between with edit_notes or humanize",
            );
        }
    }
    let bars = meter.length as f32 / meter.bar as f32;
    let same = |read: &Read| read.rhythm.repeated_bars >= SAME_BARS_MAX;
    if bars >= LOOP_BARS_MIN && drums().count() > 0 && drums().all(same) {
        found.check(
            "drums",
            "every bar of every drum is the same".into(),
            "drop a kick, add a hat roll or an open hat at the end of bars 4 and 8",
        );
    }
}

fn check_notes(studio: &mut Studio, args: CheckNotesArgs) -> ToolResult {
    if args.patterns.is_empty() {
        return Err(ToolError::Arguments(
            "name at least one pattern id; see project_snapshot".into(),
        ));
    }
    let info = info(studio)?;
    let stats = stats(studio)?;
    let patterns = args
        .patterns
        .iter()
        .map(|id| pattern(studio, *id))
        .collect::<Result<Vec<_>, _>>()?;
    let meter = meter(&info, &patterns);
    let lanes = read_lanes(&patterns, &stats, meter);
    if lanes.is_empty() {
        return Err(ToolError::Arguments("these patterns have no notes".into()));
    }
    let plain: Vec<Lane> = lanes.iter().map(|read| read.lane.clone()).collect();
    let key = args.key.or_else(|| guess_key(&plain));
    let mut found = Findings::default();
    if let Some(key) = key {
        check_pitch(&mut found, &lanes, key, meter);
    }
    check_bass(&mut found, &lanes, meter);
    for read in lanes
        .iter()
        .filter(|read| read.lane.role == LaneRole::Melodic)
    {
        check_melody(&mut found, read);
    }
    check_drums(&mut found, &lanes, meter);
    Ok(json!({
        "findings": found.sorted(),
        "key": key,
        "key_guessed": args.key.is_none(),
        "bars": round2(meter.length as f32 / meter.bar as f32),
        "lanes": lanes.iter().map(view).collect::<Vec<_>>(),
    }))
}

fn meter(info: &ProjectInfo, patterns: &[PatternDetail]) -> Meter {
    let longest = patterns.iter().map(|detail| detail.length.0).max();
    let bar = info.ticks_per_bar.0.max(1);
    Meter {
        beat: (bar / u64::from(info.numerator.max(1))).max(1),
        bar,
        length: longest.unwrap_or(bar).clamp(1, bar * BARS_READ_MAX),
    }
}

fn view(read: &Read) -> Value {
    let rhythm = &read.rhythm;
    let mut view = json!({
        "channel": read.channel,
        "name": read.name,
        "role": read.lane.role,
        "grid": rhythm.grid,
        "onsets_per_bar": round2(rhythm.onsets_per_bar),
        "off_beat": round2(rhythm.off_beat),
        "rest_share": round2(rhythm.rest_share),
        "repeated_bars": round2(rhythm.repeated_bars),
        "velocity_spread": round2(rhythm.velocity_spread),
        "note_lengths": rhythm.lengths,
    });
    if let Some(contour) = &read.contour {
        let (low, high) = contour.range;
        view["range"] = json!([note_name(low), note_name(high)]);
        view["voices"] = json!(contour.voices);
        view["intervals"] = json!(contour.intervals);
        view["steps"] = json!(round2(contour.steps));
        view["repeats"] = json!(round2(contour.repeats));
        view["leaps"] = json!(round2(contour.leaps));
    }
    view
}

pub(super) fn register(registry: &mut ToolRegistry) {
    registry.add::<CheckNotesArgs, _>(
        "check_notes",
        "Proofread written notes before rendering: pass the patterns that play together (drums, \
         808, chords, melody). Per lane it returns a rhythm grid (x starts, - holds, . rests, \
         one string per bar), the intervals of the top line in semitones, range, off-beat and \
         rest shares, how many bars repeat and the velocity spread. findings lists notes outside \
         the key, semitone clashes between lanes with bar and beat, overlapping bass notes, \
         scale runs, tunes that sit evenly on the beat, drums at one velocity and loops without \
         a change. It judges the writing only: use audition_sounds and check_mix for the sound.",
        Effect::Read,
        check_notes,
    );
}
