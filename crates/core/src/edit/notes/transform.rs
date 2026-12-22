//! The note transforms behind `NoteOp`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::{
    KEYS_PER_OCTAVE, MAX_NOTE_PIECES, MIDI_KEY_MAX, NOTE_ARP_OCTAVES_MAX, NOTE_FINE_PITCH_MAX,
    PERCENT_MAX,
};
use crate::{ChannelId, Edit, Note, NoteCurves, NoteExpression, NoteId, PatternId, Tick};

use super::types::{
    FlipAxis, HumanizeAmount, NoteChanges, NoteDirection, NoteFilter, NoteOp, Parity, QuantizeParts,
};

/// Shortest piece a chop makes, in ticks.
const MIN_PIECE: u64 = 2;
/// Base of the strum curve: tension 1 squares the curve twice (f^4).
const TENSION_BASE: f32 = 4.0;

/// What `op` does to `targets`, notes of `lane`. Legato also looks at the
/// rest of the lane; every other transform only reads `targets`.
pub fn transform_notes(lane: &[Note], targets: &[Note], op: &NoteOp) -> NoteChanges {
    match op {
        NoteOp::Quantize {
            grid,
            parts,
            strength,
            swing,
        } => replaced(quantize(targets, *grid, *parts, *strength, *swing)),
        NoteOp::Humanize { amount, seed } => replaced(humanize(targets, *amount, *seed)),
        NoteOp::Chop { lengths } => chop(targets, lengths),
        NoteOp::Glue => glue(targets),
        NoteOp::Strum {
            time,
            tension,
            velocity,
            direction,
        } => replaced(strum(targets, *time, *tension, *velocity, *direction)),
        NoteOp::Arpeggiate {
            step,
            gate,
            direction,
            octaves,
        } => arpeggiate(targets, *step, *gate, *direction, *octaves),
        NoteOp::Legato => replaced(legato(lane, targets)),
        NoteOp::Flip { axis } => replaced(flip(targets, *axis)),
        NoteOp::SnapToScale { scale } => replaced(changed(targets, |note| Note {
            key: scale.snap(note.key),
            ..note.clone()
        })),
        NoteOp::Limit { keys, velocity } => replaced(changed(targets, |note| Note {
            key: keys.map_or(note.key, |(low, high)| fold_key(note.key, low, high)),
            velocity: velocity.map_or(note.velocity, |(low, high)| {
                note.velocity.clamp(low.min(high), high.max(low))
            }),
            ..note.clone()
        })),
    }
}

/// Edits that apply `changes` to one lane, giving added notes ids from `next_id`.
pub fn note_change_edits(
    pattern: PatternId,
    channel: ChannelId,
    changes: NoteChanges,
    mut next_id: impl FnMut() -> NoteId,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    if !changes.replaced.is_empty() {
        edits.push(Edit::ReplaceNotes {
            pattern,
            channel,
            notes: changes.replaced,
        });
    }
    if !changes.removed.is_empty() {
        edits.push(Edit::RemoveNotes {
            pattern,
            channel,
            ids: changes.removed,
        });
    }
    if !changes.added.is_empty() {
        edits.push(Edit::AddNotes {
            pattern,
            channel,
            notes: changes
                .added
                .into_iter()
                .map(|note| Note {
                    id: next_id(),
                    ..note
                })
                .collect(),
        });
    }
    edits
}

/// The notes `filter` keeps, in their given order.
pub fn filter_notes(notes: &[Note], filter: &NoteFilter) -> Vec<Note> {
    let kept: Vec<Note> = notes
        .iter()
        .filter(|note| {
            filter
                .keys
                .is_none_or(|(low, high)| (low.min(high)..=high.max(low)).contains(&note.key))
                && filter.velocity.is_none_or(|(low, high)| {
                    (low.min(high)..=high.max(low)).contains(&note.velocity)
                })
        })
        .cloned()
        .collect();
    let Some(parity) = filter.parity else {
        return kept;
    };
    let mut starts: Vec<Tick> = kept.iter().map(|note| note.start).collect();
    starts.sort_unstable();
    starts.dedup();
    let odd = matches!(parity, Parity::Odd);
    kept.into_iter()
        .filter(|note| {
            let rank = starts.partition_point(|start| *start < note.start);
            rank.is_multiple_of(2) == odd
        })
        .collect()
}

fn replaced(notes: Vec<Note>) -> NoteChanges {
    NoteChanges {
        replaced: notes,
        ..NoteChanges::default()
    }
}

/// `f` applied to each note, keeping only the notes it changes.
fn changed(notes: &[Note], f: impl Fn(&Note) -> Note) -> Vec<Note> {
    notes
        .iter()
        .filter_map(|note| {
            let new = f(note);
            (new != *note).then_some(new)
        })
        .collect()
}

fn percent(value: u8) -> f64 {
    f64::from(value.min(PERCENT_MAX)) / f64::from(PERCENT_MAX)
}

/// Position of grid line `line`, with odd lines swung later.
fn line_at(line: u64, grid: u64, swing: u8) -> u64 {
    let base = line.saturating_mul(grid);
    if line % 2 == 1 {
        base.saturating_add((grid as f64 * percent(swing) / 2.0).round() as u64)
    } else {
        base
    }
}

/// The nearest (swung) grid line to `tick`; a tie goes to the later line.
fn nearest_line(tick: u64, grid: u64, swing: u8) -> u64 {
    let below = tick / grid;
    let candidates = [below.saturating_sub(1), below, below.saturating_add(1)];
    candidates
        .into_iter()
        .map(|line| line_at(line, grid, swing))
        .min_by_key(|line| (line.abs_diff(tick), u64::MAX - line))
        .unwrap_or(tick)
}

/// The nearest grid line to `end` that lies after `start`.
fn end_line(start: u64, end: u64, grid: u64, swing: u8) -> u64 {
    let line = nearest_line(end, grid, swing);
    if line > start {
        return line;
    }
    (start / grid..)
        .map(|line| line_at(line, grid, swing))
        .find(|line| *line > start)
        .unwrap_or(end)
}

fn toward(from: u64, to: u64, amount: f64) -> u64 {
    (from as f64 + (to as f64 - from as f64) * amount)
        .round()
        .max(0.0) as u64
}

fn quantize(
    notes: &[Note],
    grid: Tick,
    parts: QuantizeParts,
    strength: u8,
    swing: u8,
) -> Vec<Note> {
    let grid = grid.0;
    if grid <= 1 || strength == 0 {
        return Vec::new();
    }
    let amount = percent(strength);
    changed(notes, |note| {
        let start = note.start.0;
        let end = start.saturating_add(note.length.0);
        let new_start = match parts {
            QuantizeParts::Start | QuantizeParts::StartEnd => {
                toward(start, nearest_line(start, grid, swing), amount)
            }
            QuantizeParts::End | QuantizeParts::Length => start,
        };
        let length = match parts {
            QuantizeParts::Start => note.length.0,
            QuantizeParts::End | QuantizeParts::StartEnd => {
                let target = end_line(new_start, end, grid, swing);
                toward(end, target, amount).saturating_sub(new_start).max(1)
            }
            QuantizeParts::Length => {
                let cells = ((note.length.0 as f64 / grid as f64).round() as u64).max(1);
                toward(note.length.0, cells.saturating_mul(grid), amount).max(1)
            }
        };
        Note {
            start: Tick(new_start),
            length: Tick(length),
            ..note.clone()
        }
    })
}

/// splitmix64: small, fast and good enough for musical jitter.
pub(crate) struct SplitMix(pub(crate) u64);

impl SplitMix {
    const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
    const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
    const MIX_B: u64 = 0x94D0_49BB_1331_11EB;
    const MANTISSA_BITS: u32 = 53;

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::GAMMA);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(Self::MIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(Self::MIX_B);
        z ^ (z >> 31)
    }

    /// Uniform in 0 up to but not including `limit`, which is above 0.
    pub(crate) fn below(&mut self, limit: usize) -> usize {
        ((u128::from(self.next()) * limit as u128) >> u64::BITS) as usize
    }

    /// Uniform in -1.0 to 1.0.
    fn signed(&mut self) -> f64 {
        let unit = (self.next() >> (64 - Self::MANTISSA_BITS)) as f64
            / (1_u64 << Self::MANTISSA_BITS) as f64;
        unit * 2.0 - 1.0
    }
}

fn humanize(notes: &[Note], amount: HumanizeAmount, seed: u64) -> Vec<Note> {
    changed(notes, |note| {
        let mut random = SplitMix(seed ^ note.id.0.rotate_left(32));
        let shift = (random.signed() * amount.timing.0 as f64).round() as i64;
        let velocity = random.signed() as f32 * amount.velocity.clamp(0.0, 1.0);
        let pan = random.signed() as f32 * amount.pan.clamp(0.0, 1.0);
        let fine = random.signed() as f32 * amount.fine_pitch.clamp(0.0, NOTE_FINE_PITCH_MAX);
        let mut expr = note.expr.clone();
        if amount.fine_pitch > 0.0 {
            expr.fine_pitch =
                (expr.fine_pitch + fine).clamp(-NOTE_FINE_PITCH_MAX, NOTE_FINE_PITCH_MAX);
        }
        Note {
            start: Tick(note.start.0.saturating_add_signed(shift)),
            velocity: (note.velocity + velocity).clamp(0.0, 1.0),
            pan: (note.pan + pan).clamp(-1.0, 1.0),
            expr,
            ..*note
        }
    })
}

/// Splits each note into pieces cycling through `lengths`. The first piece
/// keeps the note's id; a note that would make one piece, or more than
/// `MAX_NOTE_PIECES`, stays whole.
fn chop(notes: &[Note], lengths: &[Tick]) -> NoteChanges {
    let mut changes = NoteChanges::default();
    if lengths.is_empty() || lengths.iter().any(|length| length.0 < MIN_PIECE) {
        return changes;
    }
    for note in notes {
        let end = note.start.saturating_add(note.length);
        let mut pieces = Vec::new();
        let mut start = note.start;
        for length in lengths.iter().cycle() {
            if start >= end || pieces.len() as u64 > MAX_NOTE_PIECES {
                break;
            }
            let piece = (*length).min(end.saturating_sub(start));
            let curves = note.expr.curves.as_ref();
            pieces.push(Note {
                start,
                length: piece,
                expr: NoteExpression {
                    curves: curves
                        .and_then(|curves| curves.slice(start.saturating_sub(note.start), piece)),
                    ..note.expr.clone()
                },
                ..*note
            });
            start = start.saturating_add(piece);
        }
        if !(2..=MAX_NOTE_PIECES).contains(&(pieces.len() as u64)) {
            continue;
        }
        let mut pieces = pieces.into_iter();
        changes.replaced.extend(pieces.next());
        changes.added.extend(pieces);
    }
    changes
}

/// Merges notes on the same key that touch or overlap into the earliest one.
fn glue(notes: &[Note]) -> NoteChanges {
    let mut by_key: BTreeMap<u8, Vec<Note>> = BTreeMap::new();
    for note in notes {
        by_key.entry(note.key).or_default().push(note.clone());
    }
    let mut changes = NoteChanges::default();
    for mut row in by_key.into_values() {
        row.sort_by_key(|note| (note.start, note.id.0));
        let mut notes = row.into_iter();
        let Some(mut current) = notes.next() else {
            continue;
        };
        let mut original = current.clone();
        for next in notes {
            let end = current.start.saturating_add(current.length);
            if next.start <= end {
                let next_end = next.start.saturating_add(next.length);
                let at = next.start.saturating_sub(current.start);
                current.expr.curves = join_curves(&current, &next, at);
                current.length = end.max(next_end).saturating_sub(current.start);
                changes.removed.push(next.id);
            } else {
                if current != original {
                    changes.replaced.push(current);
                }
                original = next.clone();
                current = next;
            }
        }
        if current != original {
            changes.replaced.push(current);
        }
    }
    changes
}

/// The curves of `first` with those of `next` from `at` ticks on.
fn join_curves(first: &Note, next: &Note, at: Tick) -> Option<Arc<NoteCurves>> {
    match (&first.expr.curves, &next.expr.curves) {
        (None, None) => None,
        (Some(first), Some(next)) => first.joined(at, next),
        (Some(first), None) => first.joined(at, &NoteCurves::default()),
        (None, Some(next)) => NoteCurves::default().joined(at, next),
    }
}

/// Notes grouped by start, each chord sorted by key then id.
fn chords(notes: &[Note]) -> BTreeMap<Tick, Vec<Note>> {
    let mut chords: BTreeMap<Tick, Vec<Note>> = BTreeMap::new();
    for note in notes {
        chords.entry(note.start).or_default().push(note.clone());
    }
    for chord in chords.values_mut() {
        chord.sort_by_key(|note| (note.key, note.id));
    }
    chords
}

/// Delays each chord note along a curve so the last one starts `time` later,
/// keeping its end (at least one tick long).
fn strum(
    notes: &[Note],
    time: Tick,
    tension: f32,
    velocity: f32,
    direction: NoteDirection,
) -> Vec<Note> {
    let exponent = TENSION_BASE.powf(tension.clamp(-1.0, 1.0));
    let change = velocity.clamp(-1.0, 1.0);
    chords(notes)
        .into_values()
        .flat_map(|mut chord| {
            if matches!(direction, NoteDirection::Down | NoteDirection::DownUp) {
                chord.reverse();
            }
            let last = chord.len().saturating_sub(1).max(1) as f32;
            changed(&chord, |note| {
                let index = chord
                    .iter()
                    .position(|other| other.id == note.id)
                    .unwrap_or_default();
                let curve = (index as f32 / last).powf(exponent);
                let delay = (time.0 as f32 * curve).round() as u64;
                let end = note.start.saturating_add(note.length);
                let start = note.start.saturating_add(Tick(delay));
                Note {
                    start,
                    length: end.saturating_sub(start).max(Tick(1)),
                    velocity: (note.velocity * (1.0 + change * curve)).clamp(0.0, 1.0),
                    ..note.clone()
                }
            })
        })
        .collect()
}

/// Chord keys in play order over `octaves`.
fn arp_order(chord: &[Note], direction: NoteDirection, octaves: u8) -> Vec<(u8, Note)> {
    let mut keys: Vec<(u8, Note)> = Vec::new();
    for octave in 0..octaves.clamp(1, NOTE_ARP_OCTAVES_MAX) {
        for note in chord {
            let key = u16::from(note.key) + u16::from(octave) * u16::from(KEYS_PER_OCTAVE);
            if let Ok(key) = u8::try_from(key)
                && key <= MIDI_KEY_MAX
                && !keys.iter().any(|(other, _)| *other == key)
            {
                keys.push((key, note.clone()));
            }
        }
    }
    keys.sort_by_key(|(key, _)| *key);
    let bounce = |keys: &[(u8, Note)]| -> Vec<(u8, Note)> {
        let back = keys.iter().rev().skip(1);
        let back = back.take(keys.len().saturating_sub(2));
        keys.iter().chain(back).cloned().collect()
    };
    match direction {
        NoteDirection::Up => keys,
        NoteDirection::Down => keys.into_iter().rev().collect(),
        NoteDirection::UpDown => bounce(&keys),
        NoteDirection::DownUp => {
            keys.reverse();
            bounce(&keys)
        }
    }
}

/// Replaces each chord (or single note over several octaves) with its keys
/// played in turn, one every `step`, until the chord's last note ends.
fn arpeggiate(
    notes: &[Note],
    step: Tick,
    gate: u8,
    direction: NoteDirection,
    octaves: u8,
) -> NoteChanges {
    let mut changes = NoteChanges::default();
    if step.0 == 0 {
        return changes;
    }
    let length = Tick(((step.0 as f64 * percent(gate.max(1))).round() as u64).max(1));
    for (start, chord) in chords(notes) {
        let order = arp_order(&chord, direction, octaves);
        if order.len() < 2 {
            continue;
        }
        let end = chord
            .iter()
            .map(|note| note.start.saturating_add(note.length))
            .max()
            .unwrap_or(start);
        let count = end.saturating_sub(start).0.div_ceil(step.0);
        if count > MAX_NOTE_PIECES {
            continue;
        }
        changes.removed.extend(chord.iter().map(|note| note.id));
        changes.added.extend(
            (0..count)
                .zip(order.iter().cycle())
                .map(|(index, (key, source))| {
                    let at = start.saturating_add(Tick(step.0 * index));
                    Note {
                        start: at,
                        length: length.min(end.saturating_sub(at)),
                        key: *key,
                        ..source.clone()
                    }
                }),
        );
    }
    changes
}

fn legato(lane: &[Note], targets: &[Note]) -> Vec<Note> {
    let mut starts: Vec<Tick> = lane.iter().map(|note| note.start).collect();
    starts.sort_unstable();
    starts.dedup();
    changed(targets, |note| {
        let next = starts.partition_point(|start| *start <= note.start);
        match starts.get(next) {
            Some(next) => Note {
                length: next.saturating_sub(note.start),
                ..note.clone()
            },
            None => note.clone(),
        }
    })
}

fn flip(notes: &[Note], axis: FlipAxis) -> Vec<Note> {
    match axis {
        FlipAxis::Time => {
            let first = notes
                .iter()
                .map(|note| note.start)
                .min()
                .unwrap_or_default();
            let last = notes
                .iter()
                .map(|note| note.start.saturating_add(note.length))
                .max()
                .unwrap_or_default();
            changed(notes, |note| Note {
                start: (first.saturating_add(last))
                    .saturating_sub(note.start.saturating_add(note.length)),
                expr: NoteExpression {
                    curves: note
                        .expr
                        .curves
                        .as_ref()
                        .and_then(|curves| curves.reversed(note.length)),
                    ..note.expr.clone()
                },
                ..*note
            })
        }
        FlipAxis::Pitch => {
            let low = notes.iter().map(|note| note.key).min().unwrap_or_default();
            let high = notes.iter().map(|note| note.key).max().unwrap_or_default();
            changed(notes, |note| Note {
                key: low + high - note.key,
                ..note.clone()
            })
        }
    }
}

/// `key` moved by octaves into `low..=high`, or clamped when the range is
/// narrower than an octave and no octave fits.
fn fold_key(key: u8, low: u8, high: u8) -> u8 {
    let (low, high) = (low.min(high), high.max(low));
    let mut folded = key;
    while folded < low && folded + KEYS_PER_OCTAVE <= MIDI_KEY_MAX {
        folded += KEYS_PER_OCTAVE;
    }
    while folded > high && folded >= KEYS_PER_OCTAVE {
        folded -= KEYS_PER_OCTAVE;
    }
    folded.clamp(low, high)
}
