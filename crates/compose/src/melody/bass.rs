//! Basslines from chord roots.

use studio_core::time::step_to_tick;

use crate::chord::check_chords;
use crate::config::SEMITONES;
use crate::error::ComposeError;
use crate::feel::{ApproachStyle, Dynamics, default_humanize, dynamics_for, genre_feel};
use crate::groove::humanize;
use crate::note::{ComposedNote, Glide};
use crate::rng::Rng;
use crate::theory::transpose;

use super::config::*;
use super::types::{BassRequest, BassRhythm};

fn template(rhythm: BassRhythm) -> &'static [BassHit] {
    match rhythm {
        BassRhythm::Sustain => SUSTAIN,
        BassRhythm::Eighths => EIGHTHS,
        BassRhythm::Offbeat => OFFBEAT,
        BassRhythm::Octaves => OCTAVES,
        BassRhythm::Syncopated => SYNCOPATED,
        BassRhythm::Sub808 => SUB808,
        BassRhythm::Glide808 => GLIDE808,
        BassRhythm::Rolling => ROLLING,
        BassRhythm::Stabs => STABS,
    }
}

/// One planned hit inside a chord: start step, length in steps, semitones
/// above the root, velocity share.
type Hit = (u32, u32, i32, f32);

fn check(request: &BassRequest) -> Result<(), ComposeError> {
    check_chords(&request.chords, request.steps_per_chord)?;
    let unit = |value: &f32| value.is_finite() && (0.0..=1.0).contains(value);
    if let Some(kick) = &request.kick {
        if kick.is_empty() || kick.len() > MAX_PATTERN_ENTRIES {
            return Err(ComposeError::OutOfBounds {
                what: "kick",
                max: MAX_PATTERN_ENTRIES as u64,
            });
        }
        if !kick.iter().all(unit) {
            return Err(ComposeError::InvalidValue {
                what: "kick",
                expected: "numbers from 0 to 1",
            });
        }
    }
    if let Some(beats) = &request.beats
        && (beats.is_empty() || beats.len() > MAX_PATTERN_ENTRIES)
    {
        return Err(ComposeError::OutOfBounds {
            what: "beats",
            max: MAX_PATTERN_ENTRIES as u64,
        });
    }
    if let Some(busyness) = request.busyness
        && !unit(&busyness)
    {
        return Err(ComposeError::InvalidValue {
            what: "busyness",
            expected: "a number from 0 to 1",
        });
    }
    Ok(())
}

/// Hits held until the next onset, at most `LOCKED_MAX_STEPS`.
fn legato(onsets: Vec<(u32, i32, f32)>, per_chord: u32) -> Vec<Hit> {
    let ends: Vec<u32> = onsets
        .iter()
        .skip(1)
        .map(|(step, ..)| *step)
        .chain([per_chord])
        .collect();
    onsets
        .into_iter()
        .zip(ends)
        .map(|((step, interval, share), end)| {
            (step, (end - step).min(LOCKED_MAX_STEPS), interval, share)
        })
        .collect()
}

/// The hits of one chord: from per-beat notes, a kick grid or the template.
fn plan_chord(request: &BassRequest, rhythm: BassRhythm, chord_start: u32) -> Vec<Hit> {
    let per_chord = request.steps_per_chord;
    if let Some(beats) = &request.beats {
        let onsets = (0..per_chord)
            .step_by(BEAT_STEPS as usize)
            .filter_map(|step| {
                let beat = (chord_start + step) / BEAT_STEPS;
                let entry = beats.get(beat as usize % beats.len()).copied().flatten()?;
                Some((step, i32::from(entry), 1.0))
            })
            .collect();
        return legato(onsets, per_chord);
    }
    if let Some(kick) = &request.kick {
        let onsets = (0..per_chord)
            .filter_map(|step| {
                let chance = kick.get((chord_start + step) as usize % kick.len())?;
                (*chance >= KICK_LOCK_THRESHOLD).then_some((step, 0, *chance))
            })
            .collect();
        return legato(onsets, per_chord);
    }
    (0..per_chord)
        .step_by(BAR_STEPS as usize)
        .flat_map(|bar| {
            template(rhythm)
                .iter()
                .map(move |(step, length, interval, share)| {
                    (bar + step, *length, i32::from(*interval), *share)
                })
        })
        .filter(|(step, ..)| *step < per_chord)
        .collect()
}

/// Thins hits below `SPARSE_BELOW` busyness; above `BUSY_FROM` splits hits
/// into two, some jumping an octave.
fn apply_busyness(hits: &mut Vec<Hit>, busyness: f32, rng: &mut Rng) {
    if busyness < SPARSE_BELOW {
        let drop = (SPARSE_BELOW - busyness) / SPARSE_BELOW;
        let mut first = true;
        hits.retain(|(step, ..)| {
            let keep = first || step % BEAT_STEPS == 0 || rng.unit() >= drop;
            first = false;
            keep
        });
    }
    if busyness > BUSY_FROM {
        let fill = (busyness - BUSY_FROM) / (1.0 - BUSY_FROM);
        let mut split = Vec::with_capacity(hits.len() * 2);
        for (step, length, interval, share) in hits.drain(..) {
            if length >= 2 && rng.unit() < fill {
                let first = length / 2;
                let jump = if rng.unit() < OCTAVE_JUMP_CHANCE {
                    i32::from(OCTAVE)
                } else {
                    0
                };
                split.push((step, first, interval, share));
                split.push((
                    step + first,
                    length - first,
                    interval + jump,
                    share * APPROACH_SHARE,
                ));
            } else {
                split.push((step, length, interval, share));
            }
        }
        *hits = split;
    }
}

/// Replaces the end of the chord with a lead-in note toward the next root.
fn approach(hits: &mut Vec<Hit>, style: ApproachStyle, per_chord: u32, root: u8, next: u8) {
    if style == ApproachStyle::None || per_chord < APPROACH_STEPS * BEAT_STEPS || root == next {
        return;
    }
    let at = per_chord - APPROACH_STEPS;
    hits.retain(|(step, ..)| *step < at);
    for hit in hits.iter_mut() {
        hit.1 = hit.1.min(at - hit.0);
    }
    let rise = i32::from(next) - i32::from(root);
    let interval = match style {
        ApproachStyle::Chromatic if rise > 0 => rise - i32::from(CHROMATIC),
        ApproachStyle::Chromatic => rise + i32::from(CHROMATIC),
        ApproachStyle::Fifth => i32::from(FIFTH),
        ApproachStyle::Octave => rise + i32::from(OCTAVE),
        ApproachStyle::None => return,
    };
    hits.push((at, APPROACH_STEPS, interval, APPROACH_SHARE));
}

/// The bass root of a chord in the octave starting at `low`.
fn root_key(request: &BassRequest, index: usize) -> Result<u8, ComposeError> {
    let chord = request
        .chords
        .get(index)
        .ok_or(ComposeError::EmptyProgression)?;
    let above = (chord.root.value() + SEMITONES - request.low % SEMITONES) % SEMITONES;
    transpose(request.low, i32::from(above))
}

/// Notes of the bassline. Hits never cross a chord change. The rhythm comes
/// from per-beat notes, a kick grid to lock to, or the rhythm template (the
/// genre's when none is named). Busyness thins or adds hits, the genre's
/// lead-in note walks into each new root, 808 lines glide between keys, and
/// velocities follow the beat.
pub fn bassline(request: &BassRequest) -> Result<Vec<ComposedNote>, ComposeError> {
    check(request)?;
    let feel = request.genre.map(genre_feel);
    let rhythm = request
        .rhythm
        .or(feel.map(|f| f.bass_rhythm))
        .unwrap_or_default();
    let style = request
        .approach
        .or(feel.map(|f| f.approach))
        .unwrap_or(ApproachStyle::None);
    let dynamics = Dynamics {
        peak: request.velocity.clamp(0.0, 1.0) * BASS_PEAK_SHARE,
        ..dynamics_for(request.genre)
    };
    let per_chord = request.steps_per_chord;
    let mut rng = Rng::new(request.seed);
    let mut notes: Vec<ComposedNote> = Vec::new();
    for index in 0..request.chords.len() {
        let root = root_key(request, index)?;
        let chord_start = index as u32 * per_chord;
        let mut hits = plan_chord(request, rhythm, chord_start);
        if let Some(busyness) = request.busyness {
            apply_busyness(&mut hits, busyness, &mut rng);
        }
        if index + 1 < request.chords.len() {
            approach(
                &mut hits,
                style,
                per_chord,
                root,
                root_key(request, index + 1)?,
            );
        }
        for (step, length, interval, share) in hits {
            let length = length.min(per_chord - step);
            if length == 0 {
                continue;
            }
            let absolute = chord_start + step;
            notes.push(ComposedNote {
                start: step_to_tick(u64::from(absolute)),
                length: step_to_tick(u64::from(length)),
                key: transpose(root, interval)?,
                velocity: dynamics.velocity(share, absolute),
                glide: Glide::Off,
            });
        }
    }
    if rhythm == BassRhythm::Glide808 {
        let mut previous: Option<u8> = None;
        for note in &mut notes {
            if previous.is_some_and(|key| key != note.key) {
                note.glide = Glide::Portamento;
            }
            previous = Some(note.key);
        }
    }
    let amount = default_humanize(request.humanize, request.genre, request.seed);
    Ok(humanize(&notes, amount))
}
