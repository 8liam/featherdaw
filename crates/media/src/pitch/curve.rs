//! What the edits do to the pitch and the time of each moment.

use studio_core::{HeardNote, Scale};

use super::config::{DRIFT_SECONDS, KEY_MAX, MS_PER_SECOND, OCTAVE, VELOCITY_MIN};
use super::types::{PitchDoc, PitchNote};
use crate::edit::DB_PER_DECADE;

/// A note's pitch movement at each hop, split into slow and fast parts.
struct Movement {
    drift: Vec<f32>,
    vibrato: Vec<f32>,
}

/// The scale note nearest `pitch`, a tie going to the lower one.
pub(super) fn snap(scale: Scale, pitch: f32) -> f32 {
    let nearest = pitch.round() as i32;
    let reach = OCTAVE as i32;
    (nearest - reach..=nearest + reach)
        .filter_map(|key| u8::try_from(key).ok())
        .filter(|key| f32::from(*key) <= KEY_MAX && scale.contains(*key))
        .map(f32::from)
        .min_by(|a, b| (a - pitch).abs().total_cmp(&(b - pitch).abs()))
        .unwrap_or(pitch)
}

impl PitchDoc {
    /// The pitch a note is centred on after its edits, in MIDI keys.
    pub fn target(&self, note: &PitchNote) -> f32 {
        let moved = note.center + note.shift;
        let amount = note.correction.unwrap_or(self.settings.correction);
        moved + amount * (snap(self.settings.scale, moved) - moved)
    }

    /// The scale note nearest `key`, for snapped moves.
    pub fn snap(&self, key: f32) -> f32 {
        snap(self.settings.scale, key)
    }

    /// The hops of the track a note covers.
    pub fn hops(&self, note: &PitchNote) -> std::ops::Range<usize> {
        let hop = self.track.hop;
        let end = note.end.div_ceil(hop).min(self.track.pitch.len());
        (note.start / hop).min(end)..end
    }

    fn movement(&self, note: &PitchNote) -> Movement {
        let away: Vec<f32> = self.track.pitch[self.hops(note)]
            .iter()
            .map(|pitch| pitch.map_or(0.0, |pitch| pitch - note.center))
            .collect();
        let hops_per_second = f64::from(self.track.sample_rate) / self.track.hop as f64;
        let reach = (DRIFT_SECONDS * hops_per_second / 2.0).round() as usize;
        let drift: Vec<f32> = (0..away.len())
            .map(|at| {
                let near = &away[at.saturating_sub(reach)..(at + reach + 1).min(away.len())];
                near.iter().sum::<f32>() / near.len() as f32
            })
            .collect();
        let vibrato = away.iter().zip(&drift).map(|(a, d)| a - d).collect();
        Movement { drift, vibrato }
    }

    /// Semitones the audio at each hop of the source moves, glides between
    /// touching notes included. Hops outside every note stay at 0.
    pub fn shifts(&self) -> Vec<f32> {
        let mut shifts = vec![0.0; self.track.pitch.len()];
        for note in &self.notes {
            let hops = self.hops(note);
            let moved = self.target(note) - note.center;
            let movement = self.movement(note);
            for ((shift, drift), vibrato) in shifts[hops]
                .iter_mut()
                .zip(movement.drift)
                .zip(movement.vibrato)
            {
                *shift = moved + (note.drift - 1.0) * drift + (note.vibrato - 1.0) * vibrato;
            }
        }
        self.glide(&mut shifts);
        shifts
    }

    /// Blends the shifts of touching notes over the transition time.
    fn glide(&self, shifts: &mut [f32]) {
        let seconds = f64::from(self.settings.transition_ms) / MS_PER_SECOND;
        let hops_per_second = f64::from(self.track.sample_rate) / self.track.hop as f64;
        let half = (seconds * hops_per_second / 2.0).round() as usize;
        let plain = shifts.to_vec();
        for pair in self.notes.windows(2) {
            let (left, right) = (self.hops(&pair[0]), self.hops(&pair[1]));
            if pair[0].end != pair[1].start || left.is_empty() || right.is_empty() {
                continue;
            }
            let half = half.min(left.len() / 2).min(right.len() / 2);
            let edge = right.start;
            for at in edge - half..edge + half {
                let t = (at + half - edge) as f32 + 0.5;
                let t = t / (2 * half) as f32;
                let weight = t * t * (3.0 - 2.0 * t);
                let before = plain[at.min(edge - 1)];
                let after = plain[at.max(edge)];
                shifts[at] = before + (after - before) * weight;
            }
        }
    }

    /// Frames of the result. It keeps the source length unless the last
    /// note was stretched past it.
    pub fn out_frames(&self) -> usize {
        self.notes
            .last()
            .map_or(0, |note| note.out_end)
            .max(self.track.frames)
    }

    /// Matching source and result frames, in order: the file's ends and
    /// every note edge. Time runs evenly between two of them.
    fn anchors(&self) -> impl Iterator<Item = (f64, f64)> {
        let ends = (self.track.frames as f64, self.out_frames() as f64);
        let edges = self.notes.iter().flat_map(|note| {
            [
                (note.start as f64, note.out_start as f64),
                (note.end as f64, note.out_end as f64),
            ]
        });
        std::iter::once((0.0, 0.0)).chain(edges).chain([ends])
    }

    /// The time map as anchor pairs.
    pub(super) fn time_map(&self) -> TimeMap {
        TimeMap {
            anchors: self.anchors().collect(),
        }
    }

    /// The notes of the result, for a MIDI pattern. The loudest note gets
    /// full velocity.
    pub fn sung_notes(&self) -> Vec<HeardNote> {
        let levels: Vec<f32> = self.notes.iter().map(|note| self.level(note)).collect();
        let loudest = levels.iter().copied().fold(f32::MIN_POSITIVE, f32::max);
        self.notes
            .iter()
            .zip(levels)
            .map(|(note, level)| HeardNote {
                start: note.out_start,
                end: note.out_end,
                key: self.target(note).round().clamp(0.0, KEY_MAX) as u8,
                velocity: (level / loudest).sqrt().clamp(VELOCITY_MIN, 1.0),
                bend: Vec::new(),
            })
            .collect()
    }

    /// The mean level of a note after its gain.
    fn level(&self, note: &PitchNote) -> f32 {
        let levels = &self.track.level[self.hops(note)];
        let mean = levels.iter().sum::<f32>() / levels.len().max(1) as f32;
        mean * db_gain(note.gain_db)
    }
}

/// The linear gain of `db`.
pub(super) fn db_gain(db: f32) -> f32 {
    10.0_f32.powf(db / DB_PER_DECADE)
}

/// Piecewise linear map between source and result frames.
pub(super) struct TimeMap {
    anchors: Vec<(f64, f64)>,
}

impl TimeMap {
    fn convert(
        &self,
        at: f64,
        from: fn(&(f64, f64)) -> f64,
        to: fn(&(f64, f64)) -> f64,
    ) -> (f64, f64) {
        // The last pair that starts at or before `at` and has a length, so
        // a stretch squeezed to nothing is skipped.
        let next = self
            .anchors
            .partition_point(|anchor| from(anchor) <= at)
            .clamp(1, self.anchors.len() - 1);
        let (a, b) = (&self.anchors[next - 1], &self.anchors[next]);
        let length = from(b) - from(a);
        if length <= 0.0 {
            return (to(b), 1.0);
        }
        let rate = (to(b) - to(a)) / length;
        (to(a) + (at - from(a)) * rate, rate)
    }

    /// The source frame heard at result frame `at`.
    pub(super) fn source(&self, at: f64) -> f64 {
        self.convert(at, |a| a.1, |a| a.0).0
    }

    /// Where source frame `at` is heard, and how much longer the audio
    /// around it takes.
    pub(super) fn result(&self, at: f64) -> (f64, f64) {
        self.convert(at, |a| a.0, |a| a.1)
    }
}
