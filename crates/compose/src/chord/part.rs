//! A playable chord part: extensions, voice leading, rhythm and dynamics.

use studio_core::time::{Tick, step_to_tick};

use crate::error::ComposeError;
use crate::feel::{
    ChordRhythm, Dynamics, STEPS_PER_BAR, default_humanize, dynamics_for, genre_feel,
};
use crate::groove::humanize;
use crate::note::{ComposedNote, sort_notes};

use super::build::check_chords;
use super::config::*;
use super::extend::extend_chord;
use super::lead::voice_lead;
use super::types::{Chord, ChordPart, ChordPartRequest, Voicing};
use super::voicing::voice_chord;

fn hits(rhythm: ChordRhythm, per_chord: u32) -> Vec<ChordHit> {
    let bar: &[ChordHit] = match rhythm {
        ChordRhythm::Sustained => return vec![(0, per_chord, 1.0)],
        ChordRhythm::Stabs => STAB_HITS,
        ChordRhythm::Pumps => PUMP_HITS,
        ChordRhythm::Broken => BROKEN_HITS,
    };
    (0..per_chord)
        .step_by(STEPS_PER_BAR as usize)
        .flat_map(|bar_start| {
            bar.iter()
                .map(move |(step, length, share)| (bar_start + step, *length, *share))
        })
        .filter(|(step, ..)| *step < per_chord)
        .collect()
}

/// The chords of the request, with extensions when a key is known.
fn extended(request: &ChordPartRequest) -> Vec<Chord> {
    let extension = request
        .extension
        .or_else(|| request.genre.map(|genre| genre_feel(genre).extension))
        .unwrap_or_default();
    request
        .chords
        .iter()
        .map(|chord| match request.key {
            Some(key) => extend_chord(*chord, key, extension),
            None => *chord,
        })
        .collect()
}

/// A chord part. Plain triads gain the genre's diatonic sevenths or ninths
/// when the key is known, chords are voice-led unless turned off, and each
/// chord plays the genre's rhythm (or the requested one) with metric accents,
/// a louder top voice and subtle seeded humanize.
pub fn chord_part(request: &ChordPartRequest) -> Result<ChordPart, ComposeError> {
    check_chords(&request.chords, request.steps_per_chord)?;
    let chords = extended(request);
    let feel = request.genre.map(genre_feel);
    let voicing = Voicing {
        style: request
            .voicing
            .map(|v| v.style)
            .or(feel.map(|f| f.voicing))
            .unwrap_or_default(),
        ..request.voicing.unwrap_or_default()
    };
    let center = feel.map_or(NEUTRAL_CENTER, |f| f.register_center);
    let voicings = if request.voice_leading.unwrap_or(true) {
        voice_lead(&chords, voicing, center)?
    } else {
        chords
            .iter()
            .map(|chord| voice_chord(*chord, voicing))
            .collect::<Result<_, _>>()?
    };
    let rhythm = request
        .rhythm
        .or(feel.map(|f| f.chord_rhythm))
        .unwrap_or_default();
    let base = dynamics_for(request.genre);
    let dynamics = Dynamics {
        peak: request.velocity.unwrap_or(base.peak * CHORD_PEAK_SHARE),
        ..base
    };
    let per_chord = request.steps_per_chord;
    let mut notes = Vec::new();
    for (index, keys) in voicings.iter().enumerate() {
        let chord_start = index as u64 * u64::from(per_chord);
        let top = keys.len().saturating_sub(1);
        for (hit_index, (step, length, share)) in hits(rhythm, per_chord).into_iter().enumerate() {
            let length = length.min(per_chord - step);
            let absolute = chord_start + u64::from(step);
            let mut ticks = step_to_tick(u64::from(length));
            if rhythm == ChordRhythm::Sustained {
                ticks = Tick(ticks.0.saturating_sub(RETRIGGER_GAP_TICKS).max(1));
            }
            let played: Vec<(usize, u8)> = match rhythm {
                ChordRhythm::Broken => keys
                    .get(hit_index % keys.len().max(1))
                    .map(|key| vec![(hit_index % keys.len().max(1), *key)])
                    .unwrap_or_default(),
                _ => keys.iter().copied().enumerate().collect(),
            };
            for (voice, key) in played {
                let voice_share = if voice == top {
                    TOP_VOICE_SHARE
                } else {
                    INNER_VOICE_SHARE
                };
                notes.push(ComposedNote {
                    start: step_to_tick(absolute),
                    length: ticks,
                    key,
                    velocity: dynamics.velocity(share * voice_share, absolute as u32),
                    glide: Default::default(),
                });
            }
        }
    }
    let amount = default_humanize(request.humanize, request.genre, request.seed);
    let mut notes = humanize(&notes, amount);
    sort_notes(&mut notes);
    Ok(ChordPart {
        chords,
        voicings,
        rhythm,
        notes,
    })
}
