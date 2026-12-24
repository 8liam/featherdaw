//! Notes that grind against each other, and bass notes that overlap.

use std::collections::BTreeSet;

use super::config::*;
use super::types::{Clash, Lane, LaneRole, Meter};
use crate::note::{ComposedNote, Glide};

fn end(note: &ComposedNote) -> u64 {
    note.start.0 + note.length.0
}

/// Notes of different pitched lanes a semitone or a minor ninth apart that
/// sound together for a quarter of a beat or more, longest first.
///
/// Two pitches that one lane plays together are a chord the writer chose, such
/// as a major seventh, so they clash nowhere. Every other pair of pitches is
/// reported once, where it grinds longest.
pub fn clashes(lanes: &[Lane], meter: Meter) -> Vec<Clash> {
    let least = (meter.beat as f32 * CLASH_BEATS) as u64;
    let pitched: Vec<(usize, &ComposedNote)> = lanes
        .iter()
        .enumerate()
        .filter(|(_, lane)| matches!(lane.role, LaneRole::Bass | LaneRole::Melodic))
        .flat_map(|(index, lane)| lane.notes.iter().map(move |note| (index, note)))
        .filter(|(_, note)| note.glide == Glide::Off)
        .collect();
    let mut chosen: BTreeSet<(u8, u8)> = BTreeSet::new();
    let mut found: Vec<Clash> = Vec::new();
    for (at, (lane_a, a)) in pitched.iter().enumerate() {
        for (lane_b, b) in pitched.iter().skip(at + 1) {
            let start = a.start.0.max(b.start.0);
            let ticks = end(a).min(end(b)).saturating_sub(start);
            if ticks < least {
                continue;
            }
            let apart = a.key.abs_diff(b.key);
            if lane_a == lane_b {
                if matches!(apart % 12, 1 | 11) {
                    chosen.insert(pitches(a.key, b.key));
                }
                continue;
            }
            if !matches!(apart, 1 | 13) {
                continue;
            }
            let clash = Clash {
                lane_a: *lane_a,
                key_a: a.key,
                lane_b: *lane_b,
                key_b: b.key,
                start,
                ticks,
            };
            let pair = pitches(a.key, b.key);
            match found
                .iter_mut()
                .find(|known| pitches(known.key_a, known.key_b) == pair)
            {
                Some(known) if known.ticks < ticks => *known = clash,
                Some(_) => {}
                None => found.push(clash),
            }
        }
    }
    found.retain(|clash| !chosen.contains(&pitches(clash.key_a, clash.key_b)));
    found.sort_by_key(|clash| std::cmp::Reverse(clash.ticks));
    found.truncate(CLASHES_MAX);
    found
}

/// Two keys without their octaves, lower one first.
fn pitches(a: u8, b: u8) -> (u8, u8) {
    let (a, b) = (a % 12, b % 12);
    (a.min(b), a.max(b))
}

/// Starts of plain notes that begin while the note before still sounds.
pub fn overlaps(notes: &[ComposedNote], meter: Meter) -> Vec<u64> {
    let least = meter.beat / GRID_PER_BEAT / 2;
    notes
        .windows(2)
        .filter_map(|pair| match pair {
            [before, after]
                if after.glide == Glide::Off
                    && after.start > before.start
                    && end(before) > after.start.0 + least =>
            {
                Some(after.start.0)
            }
            _ => None,
        })
        .collect()
}
