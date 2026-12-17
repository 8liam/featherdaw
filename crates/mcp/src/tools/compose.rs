//! Pure composing helpers. None of them edits the project; their `notes`
//! arrays go straight into `write_notes`.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_compose::{
    ArpRequest, BassRequest, Chord, ChordExtension, ChordPartRequest, ChordQuality, ChordRhythm,
    Genre, GridLane, GrooveRequest, Humanize, Key, MotifRequest, Rng, ScaleKind, Voicing,
    arpeggiate, bassline, build_groove, chord_part, genre_profile, groove_notes, motif, note_name,
    parse_progression, progressions_by_vibe, song_plan,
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
    /// Prefer progressions listed for this genre when matching a vibe, and play
    /// the chords in its style: lofi and rnb add 7ths and 9ths, house plays
    /// stabs, cinematic spreads the voicing.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Picks among matching vibe progressions and seeds humanize; same seed,
    /// same result.
    #[serde(default)]
    pub seed: u64,
    /// Steps each chord lasts; 16 is one 4/4 bar.
    #[serde(default)]
    pub steps_per_chord: Option<u32>,
    #[serde(flatten)]
    pub style: ChordStyleArgs,
}

/// How a chord part plays. Every field is optional with a musical default.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ChordStyleArgs {
    /// Range, first-chord inversion and layout (close or spread).
    #[serde(default)]
    pub voicing: Option<Voicing>,
    /// Move each chord to the nearest voicing of the one before, holding common
    /// tones. Defaults to true; false voices every chord on its own.
    #[serde(default)]
    pub voice_leading: Option<bool>,
    /// sustained, stabs, pumps (offbeat eighths) or broken (one tone at a time).
    /// Defaults to the genre's, else sustained.
    #[serde(default)]
    pub rhythm: Option<ChordRhythm>,
    /// none, sevenths or ninths, added diatonically to plain triads. Defaults to
    /// the genre's, else none.
    #[serde(default)]
    pub extension: Option<ChordExtension>,
    /// Velocity of the loudest hit, 0 to 1. Others follow the beat.
    #[serde(default)]
    pub velocity: Option<f32>,
    /// Timing and velocity looseness. Defaults to a subtle genre amount;
    /// {"timing_ticks": 0, "velocity": 0} turns it off.
    #[serde(default)]
    pub humanize: Option<Humanize>,
}

/// Arguments of `voice_chords`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoiceChordsArgs {
    /// Chords such as [{"root": "A", "quality": "minor"}], usually from chord_progression.
    pub chords: Vec<Chord>,
    /// Steps each chord lasts; 16 is one 4/4 bar.
    #[serde(default)]
    pub steps_per_chord: Option<u32>,
    /// Key of the song; needed for added 7ths and 9ths, which stay in the key.
    #[serde(default)]
    pub key: Option<Key>,
    /// Genre whose extensions, voicing, register and rhythm to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Seeds humanize.
    #[serde(default)]
    pub seed: u64,
    #[serde(flatten)]
    pub style: ChordStyleArgs,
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
    #[serde(flatten)]
    pub style: GrooveStyleArgs,
}

/// Groove options shared by `drum_groove` and `write_drum_groove`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct GrooveStyleArgs {
    /// Picks the variant, hat rolls, grid draws and humanize; same seed, same groove.
    #[serde(default)]
    pub seed: u64,
    /// Which of the genre's patterns to use (0 or 1); defaults to one picked by seed.
    #[serde(default)]
    pub variant: Option<u32>,
    /// Fills at the end of every 4th and 8th bar when the groove is 4 bars or
    /// longer. Defaults to true.
    #[serde(default)]
    pub fills: Option<bool>,
    /// Add a crash lane: a hit on the first step and after every 8-bar fill.
    #[serde(default)]
    pub crash: bool,
    /// Swing 0 (straight) to 1; defaults to the genre's.
    #[serde(default)]
    pub swing: Option<f32>,
    /// Explicit lanes from a reference: [{"lane": "kick", "steps": [16 values 0-1]}].
    /// 1 always hits, 0 never, values between are drawn per bar from the seed and
    /// play softer. Each replaces the genre's lane of that voice.
    #[serde(default)]
    pub grid: Vec<GridLane>,
    /// Timing and velocity looseness. Defaults to a subtle genre amount;
    /// {"timing_ticks": 0, "velocity": 0} turns it off.
    #[serde(default)]
    pub humanize: Option<Humanize>,
}

impl GrooveStyleArgs {
    /// The compose request for this genre and length.
    pub fn request(&self, genre: Genre, steps: u32) -> GrooveRequest {
        GrooveRequest {
            seed: self.seed,
            variant: self.variant,
            fills: self.fills,
            crash: self.crash,
            swing: self.swing,
            grid: self.grid.clone(),
            ..GrooveRequest::new(genre, steps)
        }
    }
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
    let part =
        chord_part(
            &args
                .style
                .request(chords, steps_per_chord, Some(key), args.genre, args.seed),
        )?;
    Ok(json!({
        "key": key,
        "numerals": numerals,
        "steps": steps,
        "chords": part.chords,
        "chord_names": part.chords.iter().map(|chord| chord.name()).collect::<Vec<_>>(),
        "voicings": part.voicings,
        "rhythm": part.rhythm,
        "steps_per_chord": steps_per_chord,
        "notes": part.notes,
        "alternatives": alternatives,
    }))
}

impl ChordStyleArgs {
    fn request(
        &self,
        chords: Vec<Chord>,
        steps_per_chord: u32,
        key: Option<Key>,
        genre: Option<Genre>,
        seed: u64,
    ) -> ChordPartRequest {
        ChordPartRequest {
            key,
            genre,
            voicing: self.voicing,
            voice_leading: self.voice_leading,
            rhythm: self.rhythm,
            extension: self.extension,
            velocity: self.velocity,
            seed,
            humanize: self.humanize,
            ..ChordPartRequest::new(chords, steps_per_chord)
        }
    }
}

fn voice_chords(args: VoiceChordsArgs) -> ToolResult {
    let part = chord_part(&args.style.request(
        args.chords,
        args.steps_per_chord.unwrap_or(DEFAULT_STEPS_PER_CHORD),
        args.key,
        args.genre,
        args.seed,
    ))?;
    let voiced: Vec<Value> = part
        .chords
        .iter()
        .zip(&part.voicings)
        .map(|(chord, keys)| json!({"chord": chord.name(), "keys": keys}))
        .collect();
    Ok(
        json!({"voicings": voiced, "chords": part.chords, "rhythm": part.rhythm, "notes": part.notes}),
    )
}

fn drum_groove(args: GrooveArgs) -> ToolResult {
    let request = args
        .style
        .request(args.genre, args.steps.unwrap_or(DEFAULT_GROOVE_STEPS));
    let groove = build_groove(&request)?;
    let notes = groove_notes(&groove, args.style.humanize, args.style.seed);
    let lanes: Vec<Value> = groove
        .lanes
        .iter()
        .zip(notes)
        .map(|(lane, (_, notes))| {
            let kit_key = crate::config::DRUM_SYNTH_KEYS
                .iter()
                .find(|(role, _)| *role == lane.lane)
                .map(|(_, key)| *key);
            json!({"lane": lane.lane, "kit_key": kit_key, "velocities": lane.velocities, "ratchets": lane.ratchets, "notes": notes})
        })
        .collect();
    Ok(json!({
        "genre": groove.genre,
        "steps": groove.steps,
        "swing": groove.swing,
        "variant": groove.variant,
        "fill_bars": groove.fill_bars,
        "lanes": lanes,
        "usage": "Notes sit at key 60, a sampler's default root key. On a Drum Synth or other \
                  kit, move each lane to its kit_key (General MIDI; null for crash, which \
                  Drum Synth lacks). write_drum_groove writes every lane in one step on the \
                  right keys.",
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

fn notes(
    result: Result<Vec<studio_compose::ComposedNote>, studio_compose::ComposeError>,
) -> ToolResult {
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
        "Tempo range, common keys and chord progressions (with vibe words) for a genre, its mix \
         target (loudness in LUFS, whether rap core parts stay centered) and production notes. \
         Genres include jerk, plugg, pluggnb, rage, jersey_club and uk_jerk. Pure.",
        Effect::Read,
        |_, args| Ok(serde_json::to_value(genre_profile(args.genre))?),
    );
    registry.add::<ProgressionArgs, _>(
        "chord_progression",
        "A chord progression from roman numerals or from a vibe word, with chord symbols, a \
         chords array for bassline/arpeggio/voice_chords/motif and chord-part notes ready for \
         write_notes: voice-led, with the genre's 7ths/9ths, voicing and rhythm (sustained, \
         stabs, pumps, broken), metric accents and subtle humanize. Pure.",
        Effect::Read,
        |_, args| chord_progression(args),
    );
    registry.add::<VoiceChordsArgs, _>(
        "voice_chords",
        "Voice chords in a key range (close or spread, first-chord inversion), voice-led by \
         default, and return a chord part (sustained, stabs, pumps or broken) for \
         write_notes. Pure.",
        Effect::Read,
        |_, args| voice_chords(args),
    );
    registry.add::<GrooveArgs, _>(
        "drum_groove",
        "The genre's drum groove as per-step velocities and as notes per lane (kick, snare, \
         clap, closed_hat, open_hat, perc, crash): accented velocities, ghost notes, choked \
         hats, hat rolls and stutters, fills every 4th/8th bar (a half-bar drum cut in jerk), \
         swing and subtle humanize. Jerk and uk_jerk hold 6 to 10 notes a bar (a roll counts \
         each hit; busier bars lose rolls, then their softest hits). A \
         grid of per-step probabilities replaces lanes, for grooves taken from a reference. Pure.",
        Effect::Read,
        |_, args| drum_groove(args),
    );
    registry.add::<BassRequest, _>(
        "bassline",
        "A bassline from chord roots: a rhythm template (sustain, eighths, offbeat, octaves, \
         syncopated, sub808, glide808, rolling, stabs; the genre's by default, or a song_plan \
         section's bass), a kick grid to lock to \
         or per-beat notes, busyness, lead-in notes into chord changes, 808 glides and accents. \
         Returns notes for write_notes. Pure.",
        Effect::Read,
        |_, args| notes(bassline(&args)),
    );
    registry.add::<ArpRequest, _>(
        "arpeggio",
        "An arpeggio over chords (up, down, up_down, random) at a note rate, with metric \
         accents and subtle humanize. Returns notes. Pure.",
        Effect::Read,
        |_, args| notes(arpeggiate(&args)),
    );
    registry.add::<MotifRequest, _>(
        "motif",
        "A seeded melody in a scale built from call and response phrases: rests, chord tones on \
         strong beats (give chords), mostly stepwise with leaps resolved, repeated with \
         variation, ending on the tonic or a chord tone. Same seed, same melody. Returns notes. \
         Pure.",
        Effect::Read,
        |_, args| notes(motif(&args)),
    );
    registry.add::<SongPlanArgs, _>(
        "song_plan",
        "A full arrangement for a genre: sections (intro, verse, build, drop...) with start and \
         length in ticks, energy, the elements that play, enter and exit, fill and crash hints, \
         and a per-bar energy curve. Jerk, rage and jersey club sections also carry a bass \
         rhythm (stabs or 808) and moves (drum_cut, pause, melody_mute, underwater, \
         clap_switch) with ticks. Feed it to arrange_sections. Pure.",
        Effect::Read,
        |_, args| plan(args),
    );
}
