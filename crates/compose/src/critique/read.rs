//! Rhythm, contour and key of written notes.

use std::collections::BTreeSet;

use studio_core::Tick;

use super::config::*;
use super::types::{Contour, Lane, LaneRole, Meter, Rhythm};
use crate::note::ComposedNote;
use crate::theory::{Key, PitchClass, ScaleKind};

/// A chord or single note: its start and the notes that begin with it.
type Onset<'a> = (Tick, Vec<&'a ComposedNote>);

fn onsets(notes: &[ComposedNote], meter: Meter) -> Vec<Onset<'_>> {
    let near = (grid_step(meter) as f32 * CHORD_STEP_SHARE) as u64;
    let mut found: Vec<Onset<'_>> = Vec::new();
    for note in notes {
        match found.last_mut() {
            Some((start, chord)) if note.start.0 <= start.0 + near => chord.push(note),
            _ => found.push((note.start, vec![note])),
        }
    }
    found
}

fn grid_step(meter: Meter) -> u64 {
    (meter.beat / GRID_PER_BEAT).max(1)
}

fn share(part: usize, whole: usize) -> f32 {
    if whole == 0 {
        0.0
    } else {
        part as f32 / whole as f32
    }
}

/// Nearest grid step of a tick.
fn step_of(tick: u64, step: u64) -> usize {
    ((tick + step / 2) / step) as usize
}

/// Reads the rhythm of a lane.
pub fn rhythm(notes: &[ComposedNote], meter: Meter) -> Rhythm {
    let step = grid_step(meter);
    let bars = meter.length.div_ceil(meter.bar.max(1)).max(1) as usize;
    let per_bar = (meter.bar / step).max(1) as usize;
    let starts = onsets(notes, meter);
    let mut cells = vec!['.'; bars * per_bar];
    for note in notes {
        let first = step_of(note.start.0, step);
        let last = step_of(note.start.0 + note.length.0, step).max(first + 1);
        for cell in cells.iter_mut().take(last).skip(first) {
            if *cell == '.' {
                *cell = '-';
            }
        }
    }
    for (start, _) in &starts {
        if let Some(cell) = cells.get_mut(step_of(start.0, step)) {
            *cell = 'x';
        }
    }
    let off_beat = starts
        .iter()
        .filter(|(start, _)| !(step_of(start.0, step) as u64).is_multiple_of(GRID_PER_BEAT))
        .count();
    let silent = cells.iter().filter(|cell| **cell == '.').count();
    let velocities = || notes.iter().map(|note| note.velocity);
    let spread = velocities().fold(0.0, f32::max) - velocities().fold(1.0, f32::min);
    let lengths: BTreeSet<usize> = notes
        .iter()
        .map(|note| step_of(note.length.0, (step / GRID_PER_BEAT).max(1)))
        .collect();
    Rhythm {
        onsets_per_bar: starts.len() as f32 / bars as f32,
        grid: cells
            .chunks(per_bar)
            .map(|bar| bar.iter().collect())
            .collect(),
        off_beat: share(off_beat, starts.len()),
        rest_share: share(silent, cells.len()),
        repeated_bars: repeated_bars(notes, meter, bars),
        velocity_spread: spread.max(0.0),
        lengths: lengths.len(),
    }
}

/// Share of the bars with notes that play an earlier bar again.
fn repeated_bars(notes: &[ComposedNote], meter: Meter, bars: usize) -> f32 {
    let step = grid_step(meter);
    let mut seen: Vec<Vec<(usize, u8)>> = Vec::new();
    let mut again = 0;
    let bar_ticks = meter.bar.max(1);
    for bar in 0..bars as u64 {
        let inside = bar * bar_ticks..(bar + 1) * bar_ticks;
        let written: Vec<(usize, u8)> = notes
            .iter()
            .filter(|note| inside.contains(&note.start.0))
            .map(|note| (step_of(note.start.0 - inside.start, step), note.key))
            .collect();
        if written.is_empty() {
            continue;
        }
        if seen.contains(&written) {
            again += 1;
        }
        seen.push(written);
    }
    share(again, seen.len())
}

/// Reads the top line of a lane; `None` without notes.
pub fn contour(notes: &[ComposedNote], meter: Meter) -> Option<Contour> {
    let low = notes.iter().map(|note| note.key).min()?;
    let high = notes.iter().map(|note| note.key).max()?;
    let starts = onsets(notes, meter);
    let top: Vec<(u64, i32)> = starts
        .iter()
        .filter_map(|(start, chord)| {
            let key = chord.iter().map(|note| note.key).max()?;
            Some((start.0 / meter.bar.max(1), i32::from(key)))
        })
        .collect();
    let mut intervals = String::new();
    let mut moves = Vec::new();
    for pair in top.windows(2) {
        let [(bar, from), (next_bar, to)] = pair else {
            continue;
        };
        let by = to - from;
        if !intervals.is_empty() {
            intervals.push(' ');
        }
        if next_bar != bar {
            intervals.push_str("| ");
        }
        intervals.push_str(&format!("{by:+}"));
        moves.push(by);
    }
    let count = |wanted: fn(i32) -> bool| moves.iter().filter(|by| wanted(**by)).count();
    Some(Contour {
        range: (low, high),
        voices: starts.iter().map(|(_, chord)| chord.len()).max()?,
        intervals,
        steps: share(count(is_step), moves.len()),
        repeats: share(count(|by| by == 0), moves.len()),
        leaps: share(count(|by| by.abs() > 7), moves.len()),
        longest_run: longest_run(&moves),
    })
}

fn is_step(by: i32) -> bool {
    by != 0 && by.abs() <= STEP_SEMITONES
}

fn longest_run(moves: &[i32]) -> usize {
    let (mut longest, mut run, mut way) = (0, 0, 0);
    for by in moves {
        run = match is_step(*by) {
            true if by.signum() == way => run + 1,
            true => 1,
            false => 0,
        };
        way = by.signum();
        longest = longest.max(run);
    }
    longest
}

/// Key that fits the pitched lanes best, by how long each pitch sounds.
/// Only major and natural minor are tried: loops in a minor key often take
/// both sevenths. `None` without
/// pitched notes.
pub fn guess_key(lanes: &[Lane]) -> Option<Key> {
    let mut held = [0.0_f32; OCTAVE as usize];
    let pitched = || {
        lanes
            .iter()
            .filter(|lane| matches!(lane.role, LaneRole::Bass | LaneRole::Melodic))
    };
    for note in pitched().flat_map(|lane| &lane.notes) {
        held[usize::from(note.key % 12)] += note.length.0 as f32;
    }
    let total: f32 = held.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let first_bass = pitched()
        .filter(|lane| lane.role == LaneRole::Bass)
        .filter_map(|lane| lane.notes.first())
        .min_by_key(|note| note.start)
        .map(|note| note.key % 12);
    let mut best: Option<(f32, Key)> = None;
    for scale in [ScaleKind::Minor, ScaleKind::Major] {
        for root in 0..12_u8 {
            let mut score: f32 = held
                .iter()
                .enumerate()
                .map(|(pitch, ticks)| {
                    let degree = (pitch as u8 + 12 - root) % 12;
                    ticks / total * weight(degree, scale)
                })
                .sum();
            if first_bass == Some(root) {
                score += FIRST_BASS_BONUS;
            }
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((score, Key::new(PitchClass::new(root), scale)));
            }
        }
    }
    best.map(|(_, key)| key)
}

fn weight(degree: u8, scale: ScaleKind) -> f32 {
    if !scale.intervals().contains(&degree) {
        return OUTSIDE_WEIGHT;
    }
    match degree {
        0 => TONIC_WEIGHT,
        7 => FIFTH_WEIGHT,
        3 | 4 => THIRD_WEIGHT,
        _ => SCALE_WEIGHT,
    }
}
