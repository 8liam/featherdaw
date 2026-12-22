//! Edits of a pitch doc. Each checks first and changes nothing on error.

use studio_core::{KEYS_PER_OCTAVE, PitchSheet};

use super::config::{
    AMOUNT_MAX, FORMANT_MAX, GAIN_DB_MAX, GAIN_DB_MIN, KEY_MAX, MAX_FILE_SECONDS, MIN_NOTE_SECONDS,
    TRANSITION_MS_MAX,
};
use super::error::PitchError;
use super::segment::center;
use super::types::{NoteChange, PitchDoc, PitchNote, PitchSettings};

fn within(name: &'static str, value: f32, min: f32, max: f32) -> Result<(), PitchError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(PitchError::Range {
            name,
            value,
            min,
            max,
        })
    }
}

impl PitchDoc {
    fn note(&self, index: usize) -> Result<&PitchNote, PitchError> {
        self.notes
            .get(index)
            .ok_or(PitchError::NoNote(index, self.notes.len()))
    }

    /// Shortest note, in frames.
    pub fn min_frames(&self) -> usize {
        (f64::from(self.track.sample_rate) * MIN_NOTE_SECONDS).round() as usize
    }

    /// The notes and settings, to save them.
    pub fn sheet(&self) -> PitchSheet {
        PitchSheet {
            frames: self.track.frames,
            settings: self.settings,
            notes: self.notes.clone(),
        }
    }

    /// Puts saved notes and settings back.
    pub fn restore(&mut self, sheet: &PitchSheet) -> Result<(), PitchError> {
        let in_order = |a: usize, b: usize| {
            if a <= b {
                Ok(())
            } else {
                Err(PitchError::Sheet)
            }
        };
        if sheet.frames != self.track.frames || sheet.settings.scale.root >= KEYS_PER_OCTAVE {
            return Err(PitchError::Sheet);
        }
        let mut doc = Self {
            notes: sheet.notes.clone(),
            ..self.clone()
        };
        doc.set_settings(sheet.settings)?;
        let (mut end, mut out_end) = (0, 0);
        for (index, note) in sheet.notes.iter().enumerate() {
            in_order(end, note.start)?;
            in_order(note.start + 1, note.end)?;
            in_order(out_end, note.out_start)?;
            in_order(note.out_start.saturating_add(1), note.out_end)?;
            (end, out_end) = (note.end, note.out_end);
            within("pitch", note.center, 0.0, KEY_MAX)?;
            // The same limits as for a new edit.
            let change = NoteChange {
                shift: Some(note.shift),
                correction: note.correction,
                drift: Some(note.drift),
                vibrato: Some(note.vibrato),
                formant: Some(note.formant),
                gain_db: Some(note.gain_db),
            };
            doc.change(index, change)?;
        }
        in_order(end, self.track.frames)?;
        in_order(out_end, self.out_limit())?;
        *self = doc;
        Ok(())
    }

    /// The last frame a result may reach, so its audio fits in memory.
    fn out_limit(&self) -> usize {
        (f64::from(self.track.sample_rate) * MAX_FILE_SECONDS * 2.0) as usize
    }

    /// Changes the settings of the whole file.
    pub fn set_settings(&mut self, settings: PitchSettings) -> Result<(), PitchError> {
        within("correction", settings.correction, 0.0, 1.0)?;
        within(
            "transition_ms",
            settings.transition_ms,
            0.0,
            TRANSITION_MS_MAX,
        )?;
        self.settings = settings;
        Ok(())
    }

    /// Changes one note.
    pub fn change(&mut self, index: usize, change: NoteChange) -> Result<(), PitchError> {
        let mut note = self.note(index)?.clone();
        if let Some(shift) = change.shift {
            within("pitch", note.center + shift, 0.0, KEY_MAX)?;
            note.shift = shift;
        }
        if let Some(correction) = change.correction {
            within("correction", correction, 0.0, 1.0)?;
            note.correction = Some(correction);
        }
        for (name, value, field) in [
            ("drift", change.drift, &mut note.drift),
            ("vibrato", change.vibrato, &mut note.vibrato),
        ] {
            if let Some(value) = value {
                within(name, value, 0.0, AMOUNT_MAX)?;
                *field = value;
            }
        }
        if let Some(formant) = change.formant {
            within("formant", formant, -FORMANT_MAX, FORMANT_MAX)?;
            note.formant = formant;
        }
        if let Some(gain) = change.gain_db {
            within("gain_db", gain, GAIN_DB_MIN, GAIN_DB_MAX)?;
            note.gain_db = gain;
        }
        self.notes[index] = note;
        Ok(())
    }

    /// Cuts a note in two at a frame of the result. Both halves keep its
    /// edits and get their own centre, so a slide splits into its two notes.
    pub fn split(&mut self, index: usize, at: usize) -> Result<(), PitchError> {
        let note = self.note(index)?.clone();
        let min = self.min_frames();
        if at < note.out_start + min || at + min > note.out_end {
            return Err(PitchError::Split);
        }
        let ratio = (note.end - note.start) as f64 / (note.out_end - note.out_start) as f64;
        // On a hop, so no hop belongs to both halves.
        let hop = self.track.hop;
        let cut = note.start as f64 + (at - note.out_start) as f64 * ratio;
        let cut = (cut / hop as f64).round() as usize * hop;
        if cut <= note.start || cut >= note.end {
            return Err(PitchError::Split);
        }
        let mut left = PitchNote {
            end: cut,
            out_end: at,
            ..note.clone()
        };
        let mut right = PitchNote {
            start: cut,
            out_start: at,
            ..note
        };
        self.recenter(&mut left);
        self.recenter(&mut right);
        self.notes.splice(index..=index, [left, right]);
        Ok(())
    }

    /// Joins a note with the one after it, whatever lies between them. The
    /// result keeps the first note's edits.
    pub fn join(&mut self, index: usize) -> Result<(), PitchError> {
        let first = self.note(index)?.clone();
        let next = self
            .notes
            .get(index + 1)
            .ok_or(PitchError::NothingToJoin(index))?;
        let mut joined = PitchNote {
            end: next.end,
            out_end: next.out_end,
            ..first
        };
        self.recenter(&mut joined);
        self.notes.splice(index..=index + 1, [joined]);
        Ok(())
    }

    fn recenter(&self, note: &mut PitchNote) {
        let sung: Vec<f32> = self.track.pitch[self.hops(note)]
            .iter()
            .flatten()
            .copied()
            .collect();
        if !sung.is_empty() {
            note.center = center(&sung);
        }
    }

    /// Moves a note's edges to frames of the result, stretching the audio
    /// between them. A touching neighbour gives or takes the time; a gap
    /// shrinks until it is used up.
    pub fn stretch(&mut self, index: usize, start: usize, end: usize) -> Result<(), PitchError> {
        let note = self.note(index)?.clone();
        let min = self.min_frames();
        let error = PitchError::Stretch(index);
        if end < start.saturating_add(min) {
            return Err(error);
        }
        let mut notes = self.notes.clone();
        if let Some(before) = index.checked_sub(1).map(|at| &mut notes[at]) {
            if before.out_end == note.out_start {
                before.out_end = start;
            }
            if start < before.out_end || before.out_end < before.out_start + min {
                return Err(error);
            }
        }
        if let Some(after) = notes.get_mut(index + 1) {
            if after.out_start == note.out_end {
                after.out_start = end;
            }
            if end > after.out_start || after.out_end < after.out_start + min {
                return Err(error);
            }
        } else if end
            > (self.track.frames.max(note.out_end).saturating_mul(2)).min(self.out_limit())
        {
            return Err(error);
        }
        notes[index].out_start = start;
        notes[index].out_end = end;
        self.notes = notes;
        Ok(())
    }

    /// Takes back the pitch, level, formant and time edits of a note. Its
    /// edges go back only as far as its neighbours allow.
    pub fn reset(&mut self, index: usize) -> Result<(), PitchError> {
        let note = self.note(index)?;
        let (start, end) = (note.start, note.end);
        let clean = PitchNote {
            out_start: note.out_start,
            out_end: note.out_end,
            ..PitchNote::unedited(start, end, note.center)
        };
        self.notes[index] = clean;
        // A neighbour stretched into this note's place keeps it there.
        let _ = self.stretch(index, start, end);
        Ok(())
    }

    /// Whether the result would differ from the source.
    pub fn is_edited(&self) -> bool {
        self.notes.iter().any(|note| {
            (note.out_start, note.out_end) != (note.start, note.end)
                || (note.drift, note.vibrato) != (1.0, 1.0)
                || (note.formant, note.gain_db) != (0.0, 0.0)
                || self.target(note) != note.center
        })
    }
}
