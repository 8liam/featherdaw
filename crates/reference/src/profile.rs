//! Turns a song analysis and client overrides into a [`StyleProfile`].

use studio_analysis::song::{
    ChordQuality as HeardQuality, ChordSpan, DrumGrid, KeyInfo, Mode, STEPS_PER_BAR, SongAnalysis,
};
use studio_compose::{
    Chord, ChordQuality, Genre, Key, PitchClass, ScaleKind, genre_profile, parse_progression,
};
use studio_plugin::SoundRole;

use crate::config::profile::*;
use crate::error::ReferenceError;
use crate::types::{
    BassStyle, ChordLoop, DrumStyle, Field, Meter, MixTargets, Overrides, Part, PartSound,
    SectionPlan, Sounds, Source, StyleProfile,
};

/// Pitch classes in an octave.
const PITCH_CLASSES: u8 = 12;
/// Semitones from a major tonic down to its relative minor's tonic.
const RELATIVE_MINOR_SHIFT: u8 = 9;
/// Semitones from a minor tonic up to its relative major's tonic.
const RELATIVE_MAJOR_SHIFT: u8 = 3;
/// A relative key must win by this factor to replace the analyzer's key.
const KEY_FLIP_MARGIN: f32 = 1.25;
/// Weight of one bass beat on a tonic against one chord beat.
const BASS_TONIC_WEIGHT: f32 = 0.5;
/// Confidence of a key read from the chord loop, as a share of the loop's.
const LOOP_KEY_CONFIDENCE: f32 = 0.5;

/// Numerals per semitone above the tonic in a major key, as compose parses
/// them (degree plus `b` or `#`).
const MAJOR_DEGREES: [&str; 12] = [
    "I", "bII", "II", "bIII", "III", "IV", "#IV", "V", "bVI", "VI", "bVII", "VII",
];
/// Numerals per semitone above the tonic in a natural minor key.
const MINOR_DEGREES: [&str; 12] = [
    "I", "bII", "II", "III", "#III", "IV", "#IV", "V", "VI", "#VI", "VII", "#VII",
];

/// Derives the profile. Overrides replace analyzed values.
pub fn profile_from_analysis(
    analysis: &SongAnalysis,
    overrides: &Overrides,
) -> Result<StyleProfile, ReferenceError> {
    let half = overrides.half_time.unwrap_or(false);
    let song = if half {
        halve(analysis)
    } else {
        analysis.clone()
    };
    let mut warnings = song.warnings.clone();

    let tempo = match overrides.bpm {
        Some(bpm) if bpm.is_finite() && bpm > 0.0 => Field::given(bpm),
        Some(_) => return Err(ReferenceError::Invalid("bpm must be above 0".into())),
        None => Field::new(song.tempo.bpm, song.tempo.confidence, Source::Analyzed),
    };
    let meter = match overrides.time_signature {
        Some(meter) => {
            check_meter(meter)?;
            Field::given(meter)
        }
        None => Field::new(
            Meter {
                numerator: ANALYZER_BEATS_PER_BAR,
                denominator: ANALYZER_BEAT_UNIT,
            },
            ASSUMED_METER_CONFIDENCE,
            Source::Analyzed,
        ),
    };

    let drums = Field::new(
        clean_drums(&song.drums),
        song.drums.confidence,
        Source::Analyzed,
    );
    let genre = match overrides.genre {
        Some(genre) => Field::given(genre),
        None => Field::new(
            guess_genre(tempo.value, &drums.value, &song),
            GENRE_GUESS_CONFIDENCE,
            Source::Derived,
        ),
    };

    let key = match (overrides.key, song.key) {
        (Some(key), _) => Field::given(key),
        (None, Some(heard)) => {
            let (corrected, flipped) = correct_key(heard, &Harmony::of(&song));
            if flipped {
                warnings.push(format!(
                    "the analyzer read {}; the chords and bass point to the relative {} instead",
                    key_name(heard_key(heard)),
                    key_name(corrected)
                ));
            }
            Field::new(corrected, heard.confidence, Source::Analyzed)
        }
        (None, None) => match key_from_loop(&song) {
            Some((key, confidence)) => {
                warnings.push(format!(
                    "the analyzer found no key; {} is read from the chord loop",
                    key_name(key)
                ));
                Field::new(key, confidence, Source::Derived)
            }
            None => {
                warnings.push("no key found; using the genre's first key".into());
                let fallback = genre_profile(genre.value)
                    .keys
                    .first()
                    .copied()
                    .unwrap_or_else(|| Key::new(PitchClass::new(0), ScaleKind::Minor));
                Field::new(fallback, 0.0, Source::Default)
            }
        },
    };

    let progression = progression(&song, overrides, key.value, genre.value, &mut warnings)?;
    let arrangement = arrangement(&song, &drums.value, genre.value);
    let bass = bass_style(&song, progression.value.beats_per_chord);
    let sounds = sounds(&song, genre.value);
    let mix = Field::new(
        MixTargets {
            integrated_lufs: song.loudness.integrated_lufs,
            crest_db: song.loudness.crest_db,
            bands: song.bands,
            tilt_db_per_octave: song.tilt_db_per_octave,
            stereo_width: song.stereo_width,
        },
        if song.loudness.integrated_lufs.is_some() {
            1.0
        } else {
            0.5
        },
        Source::Analyzed,
    );
    Ok(StyleProfile {
        tempo,
        meter,
        key,
        genre,
        progression,
        drums,
        bass,
        arrangement,
        sounds,
        mix,
        energy_curve: song.bars.iter().map(|bar| bar.energy).collect(),
        warnings,
    })
}

fn check_meter(meter: Meter) -> Result<(), ReferenceError> {
    let valid = (1..=32).contains(&meter.numerator)
        && meter.denominator.is_power_of_two()
        && meter.denominator <= 32;
    if valid {
        Ok(())
    } else {
        Err(ReferenceError::Invalid(
            "time_signature needs a numerator of 1 to 32 and a power-of-two denominator up to 32"
                .into(),
        ))
    }
}

/// The analysis read at half tempo: two analyzed bars become one.
fn halve(analysis: &SongAnalysis) -> SongAnalysis {
    let mut song = analysis.clone();
    song.tempo.bpm /= 2.0;
    let half_grid = |lane: &[f32]| -> Vec<f32> {
        (0..STEPS_PER_BAR)
            .map(|step| lane.get((2 * step) % STEPS_PER_BAR).copied().unwrap_or(0.0))
            .collect()
    };
    song.drums.kick = half_grid(&analysis.drums.kick);
    song.drums.snare = half_grid(&analysis.drums.snare);
    song.drums.hats = half_grid(&analysis.drums.hats);
    for section in &mut song.sections {
        section.start_bar /= 2;
        section.bar_count = section.bar_count.div_ceil(2).max(1);
    }
    song.sections
        .dedup_by(|later, earlier| later.start_bar == earlier.start_bar);
    for chord in &mut song.chords {
        chord.start_beat /= 2;
        chord.beats = chord.beats.div_ceil(2).max(1);
    }
    if let Some(progression) = &mut song.progression {
        progression.beats_per_chord = progression.beats_per_chord.div_ceil(2).max(1);
    }
    song.bass.notes = analysis.bass.notes.iter().step_by(2).copied().collect();
    song.bars = analysis
        .bars
        .chunks(2)
        .filter_map(|pair| {
            let mut bar = pair.first()?.clone();
            bar.energy = pair.iter().map(|bar| bar.energy).sum::<f32>() / pair.len() as f32;
            bar.index /= 2;
            Some(bar)
        })
        .collect();
    song.warnings
        .push("half_time: tempo, bars and chord lengths halved".into());
    song
}

/// Removes leakage between bands: kick tails, hats heard in the snare
/// band, and kicks or snares heard in the hat band.
pub fn clean_drums(grid: &DrumGrid) -> DrumStyle {
    let lane = |values: &[f32]| -> Vec<f32> {
        (0..STEPS_PER_BAR)
            .map(|step| values.get(step).copied().unwrap_or(0.0).clamp(0.0, 1.0))
            .collect()
    };
    let (raw_kick, raw_snare, raw_hats) = (lane(&grid.kick), lane(&grid.snare), lane(&grid.hats));
    let kick: Vec<f32> = (0..STEPS_PER_BAR)
        .map(|step| {
            let before = raw_kick[(step + STEPS_PER_BAR - 1) % STEPS_PER_BAR];
            let value = raw_kick[step];
            if value < KICK_TAIL_RATIO * before {
                0.0
            } else {
                value
            }
        })
        .collect();
    let snare: Vec<f32> = (0..STEPS_PER_BAR)
        .map(|step| {
            let value = raw_snare[step];
            if value < SNARE_HAT_LEAK_RATIO * raw_hats[step] {
                0.0
            } else {
                value
            }
        })
        .collect();
    let hats: Vec<f32> = (0..STEPS_PER_BAR)
        .map(|step| {
            let value = raw_hats[step];
            if value < HAT_LEAK_RATIO * kick[step].max(snare[step]) {
                0.0
            } else {
                value
            }
        })
        .collect();
    let floor = |values: Vec<f32>| -> Vec<f32> {
        values
            .into_iter()
            .map(|value| if value < MIN_HIT { 0.0 } else { value })
            .collect()
    };
    let (kick, snare, hats) = (floor(kick), floor(snare), floor(hats));
    let on_beats = (0..STEPS_PER_BAR)
        .step_by(STEPS_PER_BEAT)
        .map(|step| kick[step])
        .fold(f32::INFINITY, f32::min);
    let off_beats = kick
        .iter()
        .enumerate()
        .filter(|(step, _)| step % STEPS_PER_BEAT != 0)
        .map(|(_, value)| *value)
        .fold(0.0, f32::max);
    DrumStyle {
        four_on_the_floor: on_beats - off_beats >= FOUR_FLOOR_MARGIN,
        kick,
        snare,
        hats,
        swing: grid.swing.clamp(0.0, 1.0),
    }
}

fn heard_key(key: KeyInfo) -> Key {
    let scale = match key.mode {
        Mode::Major => ScaleKind::Major,
        Mode::Minor => ScaleKind::Minor,
    };
    Key::new(PitchClass::new(key.tonic % PITCH_CLASSES), scale)
}

/// `A minor` style name.
pub fn key_name(key: Key) -> String {
    let mode = if is_minor(key) { "minor" } else { "major" };
    format!("{} {mode}", key.root.name())
}

fn is_minor(key: Key) -> bool {
    key.scale.intervals().get(2) == Some(&3)
}

fn minorish(quality: HeardQuality) -> bool {
    matches!(
        quality,
        HeardQuality::Minor | HeardQuality::Minor7 | HeardQuality::Diminished
    )
}

fn fits(chord: &ChordSpan, tonic: u8, mode: Mode) -> bool {
    chord.root % PITCH_CLASSES == tonic && minorish(chord.quality) == (mode == Mode::Minor)
}

/// What the key checks weigh: chord spans, bass notes, and anchor chords
/// that open phrases (the song's first and last chords and the chord at
/// each section start).
struct Harmony<'a> {
    chords: &'a [ChordSpan],
    bass: &'a [Option<u8>],
    anchors: Vec<&'a ChordSpan>,
    /// Weight of one anchor: one loop's length in beats.
    anchor_weight: f32,
}

impl<'a> Harmony<'a> {
    fn of(song: &'a SongAnalysis) -> Self {
        let beats_per_bar = u32::from(ANALYZER_BEATS_PER_BAR);
        let at = |beat: u32| {
            song.chords
                .iter()
                .find(|chord| (chord.start_beat..chord.start_beat + chord.beats).contains(&beat))
        };
        let mut anchors: Vec<&ChordSpan> = song
            .sections
            .iter()
            .filter_map(|section| at(section.start_bar * beats_per_bar))
            .collect();
        anchors.extend(song.chords.first());
        anchors.extend(song.chords.last());
        let anchor_weight = song.progression.as_ref().map_or(
            (DEFAULT_BEATS_PER_CHORD * beats_per_bar) as f32,
            |progression| (progression.chords.len() as u32 * progression.beats_per_chord) as f32,
        );
        Self {
            chords: &song.chords,
            bass: &song.bass.notes,
            anchors,
            anchor_weight,
        }
    }

    /// How strongly the harmony supports `tonic` in `mode`: beats of chords
    /// on the tonic in the mode's quality, bass notes on the tonic, and
    /// anchors on the tonic chord.
    fn support(&self, tonic: u8, mode: Mode) -> f32 {
        let held: f32 = self
            .chords
            .iter()
            .filter(|chord| fits(chord, tonic, mode))
            .map(|chord| chord.beats as f32)
            .sum();
        let low = self
            .bass
            .iter()
            .flatten()
            .filter(|note| *note % PITCH_CLASSES == tonic)
            .count() as f32;
        let anchors = self
            .anchors
            .iter()
            .filter(|chord| fits(chord, tonic, mode))
            .count() as f32;
        held + BASS_TONIC_WEIGHT * low + self.anchor_weight * anchors
    }
}

/// A key read from the chord loop when the analyzer found none: the loop
/// chord whose root and quality the chords and bass support most.
fn key_from_loop(song: &SongAnalysis) -> Option<(Key, f32)> {
    let progression = song.progression.as_ref()?;
    let harmony = Harmony::of(song);
    progression
        .chords
        .iter()
        .map(|chord| {
            let mode = if minorish(chord.quality) {
                Mode::Minor
            } else {
                Mode::Major
            };
            let tonic = chord.root % PITCH_CLASSES;
            (tonic, mode, harmony.support(tonic, mode))
        })
        .fold(
            None,
            |best: Option<(u8, Mode, f32)>, candidate| match best {
                Some(best) if best.2 >= candidate.2 => Some(best),
                _ => Some(candidate),
            },
        )
        .map(|(tonic, mode, _)| {
            let key = heard_key(KeyInfo {
                tonic,
                mode,
                confidence: 0.0,
            });
            (key, progression.confidence * LOOP_KEY_CONFIDENCE)
        })
}

/// The analyzer can swap a key with its relative major or minor, as both
/// share every note. Scores both with [`Harmony::support`]: an i-VI-III-VII
/// loop and a I-V-vi-IV loop hold the same chords, so the chords that open
/// phrases decide.
fn correct_key(heard: KeyInfo, harmony: &Harmony) -> (Key, bool) {
    let relative = match heard.mode {
        Mode::Major => (
            (heard.tonic + RELATIVE_MINOR_SHIFT) % PITCH_CLASSES,
            Mode::Minor,
        ),
        Mode::Minor => (
            (heard.tonic + RELATIVE_MAJOR_SHIFT) % PITCH_CLASSES,
            Mode::Major,
        ),
    };
    let score = |tonic: u8, mode: Mode| harmony.support(tonic, mode);
    let own = score(heard.tonic % PITCH_CLASSES, heard.mode);
    let other = score(relative.0, relative.1);
    if other > own * KEY_FLIP_MARGIN {
        let flipped = KeyInfo {
            tonic: relative.0,
            mode: relative.1,
            confidence: heard.confidence,
        };
        (heard_key(flipped), true)
    } else {
        (heard_key(heard), false)
    }
}

fn compose_quality(quality: HeardQuality) -> ChordQuality {
    match quality {
        HeardQuality::Major | HeardQuality::Power => ChordQuality::Major,
        HeardQuality::Minor => ChordQuality::Minor,
        HeardQuality::Diminished => ChordQuality::Diminished,
        HeardQuality::Augmented => ChordQuality::Augmented,
        HeardQuality::Sus2 => ChordQuality::Sus2,
        HeardQuality::Sus4 => ChordQuality::Sus4,
        HeardQuality::Major7 => ChordQuality::Major7,
        HeardQuality::Minor7 => ChordQuality::Minor7,
        HeardQuality::Dominant7 => ChordQuality::Dominant7,
    }
}

/// The numeral of `chord` in `key`, in the format `parse_progression` reads.
pub fn numeral(chord: Chord, key: Key) -> String {
    let interval = usize::from(
        (chord.root.value() + PITCH_CLASSES - key.root.value() % PITCH_CLASSES) % PITCH_CLASSES,
    );
    let table = if is_minor(key) {
        &MINOR_DEGREES
    } else {
        &MAJOR_DEGREES
    };
    let degree = table.get(interval).copied().unwrap_or("I");
    let lower = matches!(
        chord.quality,
        ChordQuality::Minor
            | ChordQuality::Minor7
            | ChordQuality::Minor9
            | ChordQuality::MinorMajor7
            | ChordQuality::Diminished
            | ChordQuality::Diminished7
            | ChordQuality::HalfDiminished7
    );
    let degree = if lower {
        degree.to_lowercase()
    } else {
        degree.to_owned()
    };
    let suffix = match chord.quality {
        ChordQuality::Major | ChordQuality::Minor => "",
        ChordQuality::Diminished => "dim",
        ChordQuality::Augmented => "+",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Dominant7 | ChordQuality::Minor7 => "7",
        ChordQuality::Major7 | ChordQuality::MinorMajor7 => "maj7",
        ChordQuality::Dominant9 | ChordQuality::Minor9 => "9",
        ChordQuality::Major9 => "maj9",
        ChordQuality::Diminished7 => "dim7",
        ChordQuality::HalfDiminished7 => "m7b5",
    };
    format!("{degree}{suffix}")
}

fn chord_loop(chords: Vec<Chord>, key: Key, beats_per_chord: u32) -> ChordLoop {
    ChordLoop {
        numerals: chords
            .iter()
            .map(|chord| numeral(*chord, key))
            .collect::<Vec<_>>()
            .join("-"),
        names: chords.iter().map(|chord| chord.name()).collect(),
        chords,
        beats_per_chord,
    }
}

fn progression(
    song: &SongAnalysis,
    overrides: &Overrides,
    key: Key,
    genre: Genre,
    warnings: &mut Vec<String>,
) -> Result<Field<ChordLoop>, ReferenceError> {
    let heard_beats = song
        .progression
        .as_ref()
        .map(|progression| progression.beats_per_chord.max(1));
    if let Some(numerals) = &overrides.progression {
        let chords: Vec<Chord> = parse_progression(numerals, key)?
            .into_iter()
            .map(|step| step.chord)
            .collect();
        let beats = heard_beats.unwrap_or(DEFAULT_BEATS_PER_CHORD);
        return Ok(Field::given(chord_loop(chords, key, beats)));
    }
    if let Some(heard) = &song.progression {
        if heard
            .chords
            .iter()
            .any(|chord| chord.quality == HeardQuality::Power)
        {
            warnings.push("power chords are read as major triads".into());
        }
        let mut chords: Vec<Chord> = heard
            .chords
            .iter()
            .map(|chord| {
                Chord::new(
                    PitchClass::new(chord.root % PITCH_CLASSES),
                    compose_quality(chord.quality),
                )
            })
            .collect();
        // Start on the tonic chord when the loop holds one.
        if let Some(start) = chords
            .iter()
            .position(|chord| chord.root.value() == key.root.value())
        {
            chords.rotate_left(start);
        }
        if !chords.is_empty() {
            return Ok(Field::new(
                chord_loop(chords, key, heard.beats_per_chord.max(1)),
                heard.confidence,
                Source::Analyzed,
            ));
        }
    }
    warnings.push("no repeating chord loop; using the genre's first progression".into());
    let entry = genre_profile(genre).progressions.into_iter().next();
    let chords = match entry {
        Some(entry) => parse_progression(&entry.numerals, Key::new(key.root, entry.scale))?
            .into_iter()
            .map(|step| step.chord)
            .collect(),
        None => vec![Chord::new(
            key.root,
            if is_minor(key) {
                ChordQuality::Minor
            } else {
                ChordQuality::Major
            },
        )],
    };
    Ok(Field::new(
        chord_loop(chords, key, DEFAULT_BEATS_PER_CHORD),
        0.0,
        Source::Default,
    ))
}

/// Parts a section plays, from its activity, limited to drum lanes that
/// have hits.
fn section_parts(active: &studio_analysis::song::ActiveParts, drums: &DrumStyle) -> Vec<Part> {
    let has = |lane: &[f32]| lane.iter().any(|value| *value > 0.0);
    let mut parts = Vec::new();
    if active.kick >= PART_ON && has(&drums.kick) {
        parts.push(Part::Kick);
    }
    if active.snare >= PART_ON && has(&drums.snare) {
        parts.push(Part::Snare);
    }
    if active.hats >= PART_ON && has(&drums.hats) {
        parts.push(Part::Hats);
    }
    if active.bass >= PART_ON {
        parts.push(Part::Bass);
    }
    if active.harmony >= PART_ON {
        parts.push(Part::Chords);
    }
    if active.lead >= LEAD_ON {
        parts.push(Part::Lead);
    }
    parts
}

fn arrangement(song: &SongAnalysis, drums: &DrumStyle, genre: Genre) -> Field<Vec<SectionPlan>> {
    let sections: Vec<SectionPlan> = song
        .sections
        .iter()
        .map(|section| {
            let parts = section_parts(&section.active, drums);
            let roles = parts
                .iter()
                .map(|part| {
                    part_role(*part, Some(genre), &song.bands)
                        .as_str()
                        .to_owned()
                })
                .collect();
            SectionPlan {
                start_bar: section.start_bar,
                bars: section.bar_count,
                role: section.role,
                group: section.group.clone(),
                energy: section.energy,
                parts,
                roles,
                confidence: section.confidence,
            }
        })
        .collect();
    let confidence = if sections.is_empty() {
        0.0
    } else {
        sections
            .iter()
            .map(|section| section.confidence)
            .sum::<f32>()
            / sections.len() as f32
    };
    Field::new(sections, confidence, Source::Analyzed)
}

/// Per beat of a chord: the most common interval of the bass above the
/// chord root, over the beats of sections where the bass plays.
fn bass_style(song: &SongAnalysis, beats_per_chord: u32) -> Field<BassStyle> {
    let per_chord = beats_per_chord.max(1) as usize;
    let beats_per_bar = usize::from(ANALYZER_BEATS_PER_BAR);
    let bass_bars: Vec<bool> = {
        let total = song.bars.len();
        let mut playing = vec![false; total];
        for section in &song.sections {
            if section.active.bass >= PART_ON {
                let start = section.start_bar as usize;
                let end = (start + section.bar_count as usize).min(total);
                for slot in playing.iter_mut().take(end).skip(start) {
                    *slot = true;
                }
            }
        }
        playing
    };
    let mut counts = vec![[0_usize; PITCH_CLASSES as usize]; per_chord];
    let mut totals = vec![0_usize; per_chord];
    for chord in &song.chords {
        for beat in chord.start_beat..chord.start_beat + chord.beats {
            let index = beat as usize;
            if !bass_bars
                .get(index / beats_per_bar)
                .copied()
                .unwrap_or(false)
            {
                continue;
            }
            let position = (beat - chord.start_beat) as usize % per_chord;
            totals[position] += 1;
            if let Some(Some(note)) = song.bass.notes.get(index) {
                let interval = (note % PITCH_CLASSES + PITCH_CLASSES - chord.root % PITCH_CLASSES)
                    % PITCH_CLASSES;
                counts[position][usize::from(interval)] += 1;
            }
        }
    }
    let pattern: Vec<Option<i8>> = counts
        .iter()
        .zip(&totals)
        .map(|(count, total)| {
            let (interval, best) = count
                .iter()
                .enumerate()
                .max_by_key(|(_, count)| **count)
                .map_or((0, 0), |(interval, count)| (interval, *count));
            let enough = *total > 0 && best as f32 >= BASS_PATTERN_MIN_SHARE * *total as f32;
            enough.then(|| i8::try_from(interval).unwrap_or(0))
        })
        .collect();
    let usable =
        song.bass.confidence >= BASS_PATTERN_MIN_CONFIDENCE && pattern.iter().any(Option::is_some);
    Field::new(
        BassStyle {
            busyness: song.bass.busyness.clamp(0.0, 1.0),
            beats: usable.then_some(pattern),
        },
        song.bass.confidence,
        Source::Analyzed,
    )
}

/// Genres the guess picks from. The underground rap genres share tempos and
/// sparse kits with trap and drill, so the guess leaves them to an override.
const GENRES: [Genre; 10] = [
    Genre::Lofi,
    Genre::Trap,
    Genre::House,
    Genre::Techno,
    Genre::Drill,
    Genre::Pop,
    Genre::Cinematic,
    Genre::Ambient,
    Genre::Rnb,
    Genre::Dnb,
];

fn guess_genre(bpm: f32, drums: &DrumStyle, song: &SongAnalysis) -> Genre {
    let no_drums = drums
        .kick
        .iter()
        .chain(&drums.snare)
        .all(|value| *value == 0.0);
    let busy_hats = drums.hats.iter().filter(|value| **value > 0.0).count() >= BUSY_HAT_STEPS;
    let calm =
        song.texture.sustain >= SUSTAINED_TEXTURE && song.texture.onset_rate < CALM_ONSET_RATE;
    let score = |genre: Genre| -> f32 {
        let profile = genre_profile(genre);
        let (low, high) = (profile.bpm_min.0 as f32, profile.bpm_max.0 as f32);
        let distance = if bpm < low {
            low - bpm
        } else if bpm > high {
            bpm - high
        } else {
            0.0
        };
        let mut score = 1.0 - distance / GENRE_TEMPO_FALLOFF_BPM;
        let traits = match genre {
            Genre::House | Genre::Techno => drums.four_on_the_floor,
            Genre::Lofi | Genre::Rnb => drums.swing >= SWUNG,
            Genre::Trap | Genre::Drill | Genre::Dnb => busy_hats,
            Genre::Ambient | Genre::Cinematic => calm || no_drums,
            Genre::Pop => !drums.four_on_the_floor && !busy_hats,
            Genre::Jerk | Genre::UkJerk | Genre::Rage | Genre::Plugg | Genre::Pluggnb => {
                !drums.four_on_the_floor && !busy_hats
            }
            Genre::JerseyClub => !busy_hats,
        };
        if traits {
            score += GENRE_TRAIT_BONUS;
        }
        score
    };
    GENRES
        .into_iter()
        .fold((Genre::Pop, f32::NEG_INFINITY), |best, genre| {
            let value = score(genre);
            if value > best.1 { (genre, value) } else { best }
        })
        .0
}

/// The palette role a part plays.
pub fn part_role(
    part: Part,
    genre: Option<Genre>,
    bands: &studio_analysis::song::BandLevels,
) -> SoundRole {
    match part {
        Part::Kick => SoundRole::Kick,
        Part::Snare => match genre {
            Some(Genre::House | Genre::Trap | Genre::Drill) => SoundRole::Clap,
            _ => SoundRole::Snare,
        },
        Part::Hats => SoundRole::Hat,
        Part::Bass => {
            let urban = matches!(genre, Some(Genre::Trap | Genre::Drill));
            if urban || bands.sub >= bands.bass - SUB_BASS_MARGIN_DB {
                SoundRole::SubBass
            } else {
                SoundRole::Bass
            }
        }
        Part::Chords => match genre {
            Some(Genre::Ambient | Genre::Cinematic) => SoundRole::Pad,
            _ => SoundRole::Keys,
        },
        Part::Lead => match genre {
            Some(Genre::House | Genre::Lofi) => SoundRole::Pluck,
            _ => SoundRole::Lead,
        },
    }
}

/// Brightness 0 to 1 from the spectral centroid, on a log scale.
pub fn brightness(centroid_hz: f32) -> f32 {
    let span = (BRIGHT_CENTROID_HZ / DARK_CENTROID_HZ).ln();
    ((centroid_hz.max(1.0) / DARK_CENTROID_HZ).ln() / span).clamp(0.0, 1.0)
}

fn sounds(song: &SongAnalysis, genre: Genre) -> Field<Sounds> {
    Field::new(
        Sounds {
            brightness: brightness(song.texture.centroid_hz),
            sustain: song.texture.sustain,
            parts: Part::ALL
                .into_iter()
                .map(|part| PartSound {
                    part,
                    role: part_role(part, Some(genre), &song.bands)
                        .as_str()
                        .to_owned(),
                })
                .collect(),
        },
        GENRE_GUESS_CONFIDENCE,
        Source::Derived,
    )
}

/// The profile as a few lines of text.
pub fn summary(profile: &StyleProfile) -> String {
    let sections: Vec<String> = profile
        .arrangement
        .value
        .iter()
        .map(|section| {
            let parts: Vec<&str> = section.parts.iter().map(|part| part.as_str()).collect();
            format!(
                "bar {} {:?} {} bars [{}]",
                section.start_bar,
                section.role,
                section.bars,
                parts.join(", ")
            )
        })
        .collect();
    let lufs = profile
        .mix
        .value
        .integrated_lufs
        .map_or_else(|| "unknown".to_owned(), |lufs| format!("{lufs:.1} LUFS"));
    format!(
        "{:.1} BPM ({:.2}), {} ({:.2}), loop {} ({:.2}), genre {:?} ({:.2}), loudness {lufs}.\n\
         Sections: {}.",
        profile.tempo.value,
        profile.tempo.confidence,
        key_name(profile.key.value),
        profile.key.confidence,
        profile.progression.value.numerals,
        profile.progression.confidence,
        profile.genre.value,
        profile.genre.confidence,
        sections.join("; ")
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]

    use super::*;

    fn grid(kick: [f32; 16], snare: [f32; 16], hats: [f32; 16]) -> DrumGrid {
        DrumGrid {
            kick: kick.to_vec(),
            snare: snare.to_vec(),
            hats: hats.to_vec(),
            swing: 0.0,
            bars_used: 16,
            confidence: 1.0,
        }
    }

    #[test]
    fn cleaning_removes_tails_and_leakage() {
        let k = 0.85;
        let t = 0.62;
        let cleaned = clean_drums(&grid(
            [k, t, 0., 0., k, t, 0., 0., k, t, 0., 0., k, t, 0., 0.],
            [
                0., 0., 0.25, 0., 0.9, 0., 0.25, 0., 0., 0., 0.25, 0., 0.9, 0., 0.25, 0.,
            ],
            [
                0.35, 0., 0.9, 0., 0.72, 0., 0.9, 0., 0.35, 0., 0.9, 0., 0.72, 0., 0.9, 0.,
            ],
        ));
        for step in 0..16 {
            let on_beat = step % 4 == 0;
            assert_eq!(cleaned.kick[step] > 0.0, on_beat, "kick {step}");
            assert_eq!(
                cleaned.snare[step] > 0.0,
                step == 4 || step == 12,
                "snare {step}"
            );
            assert_eq!(cleaned.hats[step] > 0.0, step % 4 == 2, "hats {step}");
        }
        assert!(cleaned.four_on_the_floor);
    }

    #[test]
    fn numerals_parse_back_to_the_same_chords() {
        let a_minor = Key::new(PitchClass::new(9), ScaleKind::Minor);
        let c_major = Key::new(PitchClass::new(0), ScaleKind::Major);
        for key in [a_minor, c_major] {
            for root in 0..12 {
                for quality in [
                    ChordQuality::Major,
                    ChordQuality::Minor,
                    ChordQuality::Dominant7,
                ] {
                    let chord = Chord::new(PitchClass::new(root), quality);
                    let text = numeral(chord, key);
                    let parsed = parse_progression(&text, key).unwrap();
                    assert_eq!(parsed[0].chord, chord, "{text} in {}", key_name(key));
                }
            }
        }
        let loop_text: Vec<String> = [(9, ChordQuality::Minor), (5, ChordQuality::Major)]
            .into_iter()
            .map(|(root, quality)| numeral(Chord::new(PitchClass::new(root), quality), a_minor))
            .collect();
        assert_eq!(loop_text, ["i", "VI"]);
    }

    #[test]
    fn relative_major_flips_to_minor_when_chords_say_so() {
        let span = |start_beat, beats, root, quality| ChordSpan {
            start_beat,
            beats,
            root,
            quality,
            numeral: None,
            confidence: 1.0,
        };
        // C major heard, but A minor opens the phrases.
        let chords = vec![
            span(0, 8, 9, HeardQuality::Minor),
            span(8, 4, 5, HeardQuality::Major),
            span(12, 4, 0, HeardQuality::Major),
            span(16, 8, 9, HeardQuality::Minor),
        ];
        let heard = KeyInfo {
            tonic: 0,
            mode: Mode::Major,
            confidence: 0.6,
        };
        let harmony = Harmony {
            chords: &chords,
            bass: &[Some(45); 8],
            anchors: vec![&chords[0], &chords[3]],
            anchor_weight: 16.0,
        };
        let (key, flipped) = correct_key(heard, &harmony);
        assert!(flipped);
        assert_eq!(key_name(key), "A minor");
    }

    #[test]
    fn brightness_maps_centroid_on_a_log_scale() {
        assert_eq!(brightness(DARK_CENTROID_HZ), 0.0);
        assert_eq!(brightness(BRIGHT_CENTROID_HZ), 1.0);
        assert!(brightness(1_000.0) > 0.3 && brightness(1_000.0) < 0.6);
    }
}
