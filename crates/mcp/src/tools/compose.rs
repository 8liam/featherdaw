//! Pure composing helpers. None of them edits the project; their `notes`
//! arrays go straight into `write_notes`.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_compose::{
    ArpRequest, BassRequest, Chord, ChordQuality, Genre, Humanize, Key, MotifRequest, Rng,
    ScaleKind, Voicing, arpeggiate, bassline, chord_notes, genre_profile, groove, humanize,
    lane_notes, motif, note_name, parse_progression, progressions_by_vibe, song_plan, voice_chord,
};
use studio_core::time::TimeSignature;

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::config::{DEFAULT_GROOVE_STEPS, DEFAULT_STEPS_PER_CHORD};
use crate::error::ToolError;

/// Arguments of `scale_info`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScaleInfoArgs {
    /// A key to describe, such as {"root": "A", "scale": "minor"}. Omit to list
    /// only the scales, genres and chord qualities.
    #[serde(default)]
    pub key: Option<Key>,
    /// Lowest MIDI key to list scale keys from; defaults to 48 (C3).
    #[serde(default)]
    pub low: Option<u8>,
    /// Highest MIDI key to list scale keys up to; defaults to 72 (C5).
    #[serde(default)]
    pub high: Option<u8>,
}

/// Arguments that name a genre.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenreArgs {
    /// Genre.
    pub genre: Genre,
}

/// Arguments of `chord_progression`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProgressionArgs {
    /// Key of the song, such as {"root": "A", "scale": "minor"}. With a vibe, the
    /// scale comes from the chosen progression and only the root is used.
    pub key: Key,
    /// Roman numerals such as "i-VI-III-VII" or "ii7 V7 Imaj7". Give this or vibe.
    #[serde(default)]
    pub numerals: Option<String>,
    /// Mood word such as dark, chill, sad, uplifting, epic, dreamy. Give this or numerals.
    #[serde(default)]
    pub vibe: Option<String>,
    /// Prefer progressions listed for this genre when matching a vibe.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Picks among matching vibe progressions; same seed, same pick.
    #[serde(default)]
    pub seed: u64,
    /// Steps each chord lasts; 16 is one 4/4 bar.
    #[serde(default)]
    pub steps_per_chord: Option<u32>,
    /// Range, inversion and spread of the block-chord notes.
    #[serde(default)]
    pub voicing: Option<Voicing>,
    /// Velocity of the chord notes, 0 to 1.
    #[serde(default)]
    pub velocity: Option<f32>,
}

/// Arguments of `voice_chords`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoiceChordsArgs {
    /// Chords such as [{"root": "A", "quality": "minor"}], usually from chord_progression.
    pub chords: Vec<Chord>,
    /// Range, inversion and spread.
    #[serde(default)]
    pub voicing: Option<Voicing>,
    /// Steps each chord lasts; 16 is one 4/4 bar.
    #[serde(default)]
    pub steps_per_chord: Option<u32>,
    /// Velocity, 0 to 1.
    #[serde(default)]
    pub velocity: Option<f32>,
}

/// Arguments of `drum_groove`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GrooveArgs {
    /// Genre whose drum pattern to use.
    pub genre: Genre,
    /// Pattern length in steps; 16 is one 4/4 bar. The genre pattern repeats.
    #[serde(default)]
    pub steps: Option<u32>,
    /// Seeded timing and velocity looseness.
    #[serde(default)]
    pub humanize: Option<Humanize>,
}

/// Arguments of `song_plan`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SongPlanArgs {
    /// Genre whose arrangement to use.
    pub genre: Genre,
    /// Beats per bar; defaults to 4.
    #[serde(default)]
    pub numerator: Option<u8>,
    /// Beat unit; defaults to 4.
    #[serde(default)]
    pub denominator: Option<u8>,
}

fn scale_info(args: ScaleInfoArgs) -> ToolResult {
    let mut result = json!({
        "scales": ScaleKind::ALL,
        "genres": Genre::ALL,
        "chord_qualities": ChordQuality::ALL,
        "note_names": "Sharps or flats, with an octave for MIDI keys: C4 is key 60.",
    });
    if let Some(key) = args.key {
        let low = args.low.unwrap_or(48);
        let high = args.high.unwrap_or(72);
        let keys = key.keys_in(low, high);
        result["key"] = json!({
            "key": key,
            "pitches": key.pitches(),
            "midi_keys": keys,
            "names": keys.iter().map(|k| note_name(*k)).collect::<Vec<_>>(),
        });
    }
    Ok(result)
}

fn all_vibes() -> Vec<String> {
    let mut vibes: Vec<String> = Genre::ALL
        .into_iter()
        .flat_map(|genre| genre_profile(genre).progressions)
        .flat_map(|entry| entry.vibes)
        .collect();
    vibes.sort();
    vibes.dedup();
    vibes
}

fn chord_progression(args: ProgressionArgs) -> ToolResult {
    let (numerals, key, alternatives) = match (args.numerals, args.vibe) {
        (Some(numerals), None) => (numerals, args.key, Vec::new()),
        (None, Some(vibe)) => {
            let mut matches = progressions_by_vibe(&vibe);
            if let Some(genre) = args.genre
                && matches.iter().any(|found| found.genre == genre)
            {
                matches.retain(|found| found.genre == genre);
            }
            let picked = Rng::new(args.seed).pick(&matches).cloned().ok_or_else(|| {
                ToolError::Arguments(format!(
                    "no progression has the vibe {vibe:?}; known vibes: {}",
                    all_vibes().join(", ")
                ))
            })?;
            let key = Key::new(args.key.root, picked.progression.scale);
            let alternatives: Vec<Value> = matches
                .iter()
                .map(|found| json!({"genre": found.genre, "numerals": found.progression.numerals, "scale": found.progression.scale}))
                .collect();
            (picked.progression.numerals, key, alternatives)
        }
        _ => {
            return Err(ToolError::Arguments(
                "give exactly one of numerals or vibe".into(),
            ));
        }
    };
    let steps = parse_progression(&numerals, key)?;
    let chords: Vec<Chord> = steps.iter().map(|step| step.chord).collect();
    let steps_per_chord = args.steps_per_chord.unwrap_or(DEFAULT_STEPS_PER_CHORD);
    let notes = chord_notes(
        &chords,
        args.voicing.unwrap_or_default(),
        steps_per_chord,
        args.velocity.unwrap_or(studio_compose::DEFAULT_VELOCITY),
    )?;
    Ok(json!({
        "key": key,
        "numerals": numerals,
        "steps": steps,
        "chords": chords,
        "steps_per_chord": steps_per_chord,
        "notes": notes,
        "alternatives": alternatives,
    }))
}

fn voice_chords(args: VoiceChordsArgs) -> ToolResult {
    let voicing = args.voicing.unwrap_or_default();
    let voiced = args
        .chords
        .iter()
        .map(|chord| {
            Ok(json!({"chord": chord.name(), "keys": voice_chord(*chord, voicing)?}))
        })
        .collect::<Result<Vec<Value>, ToolError>>()?;
    let notes = chord_notes(
        &args.chords,
        voicing,
        args.steps_per_chord.unwrap_or(DEFAULT_STEPS_PER_CHORD),
        args.velocity.unwrap_or(studio_compose::DEFAULT_VELOCITY),
    )?;
    Ok(json!({"voicings": voiced, "notes": notes}))
}

fn drum_groove(args: GrooveArgs) -> ToolResult {
    let groove = groove(args.genre, args.steps.unwrap_or(DEFAULT_GROOVE_STEPS))?;
    let lanes: Vec<Value> = groove
        .lanes
        .iter()
        .map(|lane| {
            let mut notes = lane_notes(lane, groove.swing);
            if let Some(amount) = args.humanize {
                notes = humanize(&notes, amount);
            }
            json!({"lane": lane.lane, "velocities": lane.velocities, "notes": notes})
        })
        .collect();
    Ok(json!({
        "genre": groove.genre,
        "steps": groove.steps,
        "swing": groove.swing,
        "lanes": lanes,
        "usage": "Notes sit at key 60, a sampler's default root key. Pass each lane's notes to \
                  write_notes, or call write_drum_groove to write every lane in one step.",
    }))
}

fn plan(args: SongPlanArgs) -> ToolResult {
    let signature = TimeSignature {
        numerator: args.numerator.unwrap_or(4),
        denominator: args.denominator.unwrap_or(4),
    };
    if !signature.is_valid() {
        return Err(ToolError::Arguments(format!(
            "time signature {}/{} is not supported",
            signature.numerator, signature.denominator
        )));
    }
    Ok(serde_json::to_value(song_plan(args.genre, signature))?)
}

fn notes(result: Result<Vec<studio_compose::ComposedNote>, studio_compose::ComposeError>) -> ToolResult {
    Ok(json!({"notes": result?}))
}

/// Registers the composing helpers.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<ScaleInfoArgs, _>(
        "scale_info",
        "Lists scales, genres and chord qualities. With a key, also its pitch classes and the MIDI \
         keys of the scale in a range. Pure: does not edit the project.",
        Effect::Read,
        |_, args| scale_info(args),
    );
    registry.add::<GenreArgs, _>(
        "genre_profile",
        "Tempo range, common keys and chord progressions (with vibe words) for a genre. Pure.",
        Effect::Read,
        |_, args| Ok(serde_json::to_value(genre_profile(args.genre))?),
    );
    registry.add::<ProgressionArgs, _>(
        "chord_progression",
        "A chord progression from roman numerals or from a vibe word, with chord symbols, a \
         chords array for bassline/arpeggio/voice_chords and block-chord notes ready for \
         write_notes. Pure.",
        Effect::Read,
        |_, args| chord_progression(args),
    );
    registry.add::<VoiceChordsArgs, _>(
        "voice_chords",
        "Voice chords in a key range (close or spread, inversions) and return held block-chord \
         notes for write_notes. Pure.",
        Effect::Read,
        |_, args| voice_chords(args),
    );
    registry.add::<GrooveArgs, _>(
        "drum_groove",
        "The genre's drum pattern as per-step velocities and as notes per lane (kick, snare, \
         clap, closed_hat, open_hat, perc), swing applied. Pure.",
        Effect::Read,
        |_, args| drum_groove(args),
    );
    registry.add::<BassRequest, _>(
        "bassline",
        "A bassline from chord roots with a rhythm template (sustain, eighths, offbeat, octaves, \
         syncopated, sub808). Returns notes for write_notes. Pure.",
        Effect::Read,
        |_, args| notes(bassline(&args)),
    );
    registry.add::<ArpRequest, _>(
        "arpeggio",
        "An arpeggio over chords (up, down, up_down, random) at a note rate. Returns notes. Pure.",
        Effect::Read,
        |_, args| notes(arpeggiate(&args)),
    );
    registry.add::<MotifRequest, _>(
        "motif",
        "A short seeded melody that stays in a scale. Same seed, same melody. Returns notes. Pure.",
        Effect::Read,
        |_, args| notes(motif(&args)),
    );
    registry.add::<SongPlanArgs, _>(
        "song_plan",
        "A full arrangement for a genre: sections (intro, verse, build, drop...) with start and \
         length in ticks, energy and the elements that should play. Feed it to arrange_sections. Pure.",
        Effect::Read,
        |_, args| plan(args),
    );
}
