//! Note lengths for tempo-synced times and rates.

/// Synced note choices. The first is "Off" (free time or rate).
pub(in crate::builtin) const NOTE_LABELS: [&str; 13] = [
    "Off", "1/64", "1/32", "1/16T", "1/16", "1/8T", "1/8", "1/8D", "1/4", "1/4D", "1/2", "1/1",
    "2/1",
];
/// Length of each choice in beats (quarter notes). Zero is off.
pub(in crate::builtin) const NOTE_BEATS: [f64; 13] = [
    0.0,
    1.0 / 16.0,
    0.125,
    1.0 / 6.0,
    0.25,
    1.0 / 3.0,
    0.5,
    0.75,
    1.0,
    1.5,
    2.0,
    4.0,
    8.0,
];
/// Seconds in a minute.
const SECONDS_PER_MINUTE: f64 = 60.0;

/// The note choice nearest `value`.
pub(in crate::builtin) fn note_index(value: f64) -> usize {
    value.round().clamp(0.0, (NOTE_BEATS.len() - 1) as f64) as usize
}

/// Seconds of a synced note at `tempo`, or `None` when the choice is off or
/// the host gives no tempo.
pub(in crate::builtin) fn note_seconds(index: usize, tempo: f64) -> Option<f64> {
    let beats = NOTE_BEATS.get(index).copied().unwrap_or(0.0);
    (beats > 0.0 && tempo > 0.0).then(|| beats * SECONDS_PER_MINUTE / tempo)
}

/// A rate in hertz: one cycle per synced note, or `free` when not synced.
pub(in crate::builtin) fn synced_rate(index: usize, tempo: f64, free: f64) -> f64 {
    note_seconds(index, tempo).map_or(free, |seconds| 1.0 / seconds)
}
