//! The open notes: edits with undo, and the moves the gestures make.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use studio_core::{ClipId, PitchSheet};
use studio_media::edit::AudioDoc;
use studio_media::pitch::{KEY_MAX, NoteChange, PitchDoc, PitchError};

use super::config::{OCTAVE, ON_KEY, UNDO_MAX};
use super::types::{Edge, Voice};

impl Voice {
    pub(super) fn new(
        path: PathBuf,
        clip: Option<ClipId>,
        audio: Arc<AudioDoc>,
        doc: PitchDoc,
    ) -> Self {
        Self {
            path,
            clip,
            audio,
            marks: Arc::default(),
            shifts: Arc::new(doc.shifts()),
            loudest: doc
                .track
                .level
                .iter()
                .copied()
                .fold(f32::MIN_POSITIVE, f32::max),
            heard: doc.clone(),
            kept: doc.clone(),
            doc,
            held: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Shows notes saved in the project. The ones they replace can be
    /// brought back with undo, except right after opening.
    pub(super) fn adopt(&mut self, sheet: Option<&PitchSheet>) -> Result<(), PitchError> {
        let mut doc = self.heard.clone();
        if let Some(sheet) = sheet {
            doc.restore(sheet)?;
        }
        if doc != self.kept {
            self.kept = doc.clone();
            self.redo.clear();
            self.undo.push(self.doc.clone());
            self.show(doc);
        }
        Ok(())
    }

    fn show(&mut self, doc: PitchDoc) {
        self.shifts = Arc::new(doc.shifts());
        self.doc = doc;
    }

    /// Shows the notes from before the drag with `change` made to them. On
    /// error the notes stay as the drag last left them.
    pub(super) fn drag(
        &mut self,
        change: impl FnOnce(&mut PitchDoc) -> Result<(), PitchError>,
    ) -> Result<(), PitchError> {
        let mut doc = self.held.as_ref().unwrap_or(&self.doc).clone();
        change(&mut doc)?;
        if self.held.is_none() {
            self.held = Some(self.doc.clone());
        }
        self.show(doc);
        Ok(())
    }

    /// Ends a drag: what it changed becomes one undo step.
    pub(super) fn commit(&mut self) {
        let Some(before) = self.held.take() else {
            return;
        };
        if before.notes == self.doc.notes && before.settings == self.doc.settings {
            return;
        }
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > UNDO_MAX {
            self.undo.remove(0);
        }
    }

    /// Makes `change` as one undo step.
    pub(super) fn edit(
        &mut self,
        change: impl FnOnce(&mut PitchDoc) -> Result<(), PitchError>,
    ) -> Result<(), PitchError> {
        self.commit();
        self.drag(change)?;
        self.commit();
        Ok(())
    }

    pub(super) fn undo(&mut self) -> bool {
        self.commit();
        let Some(doc) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.doc.clone());
        self.show(doc);
        true
    }

    pub(super) fn redo(&mut self) -> bool {
        self.commit();
        let Some(doc) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.doc.clone());
        self.show(doc);
        true
    }
}

/// Moves `notes` by `keys`. The `grabbed` note lands on the scale and the
/// others keep their distance to it; `free` leaves every note where the
/// pointer puts it, with no correction.
pub(super) fn move_notes(
    doc: &mut PitchDoc,
    notes: &BTreeSet<usize>,
    grabbed: usize,
    keys: f32,
    free: bool,
) -> Result<(), PitchError> {
    let Some(held) = doc.notes.get(grabbed) else {
        return Err(PitchError::NoNote(grabbed, doc.notes.len()));
    };
    let from = doc.target(held);
    let by = if free {
        keys
    } else {
        doc.snap(from + keys) - from
    };
    for &index in notes {
        let Some(note) = doc.notes.get(index) else {
            continue;
        };
        let shift = doc.target(note) + by - note.center;
        let correction = free.then_some(0.0);
        doc.change(
            index,
            NoteChange {
                shift: Some(shift),
                correction,
                ..NoteChange::default()
            },
        )?;
    }
    Ok(())
}

/// Moves each of `notes` to the next scale key above, or below.
pub(super) fn step_notes(
    doc: &mut PitchDoc,
    notes: &BTreeSet<usize>,
    up: bool,
) -> Result<(), PitchError> {
    let scale = doc.settings.scale;
    for &index in notes {
        let Some(note) = doc.notes.get(index) else {
            continue;
        };
        let at = doc.target(note);
        let mut keys = (0..=KEY_MAX as u8).filter(|key| scale.contains(*key));
        let next = if up {
            keys.find(|key| f32::from(*key) > at + ON_KEY)
        } else {
            keys.rfind(|key| f32::from(*key) < at - ON_KEY)
        };
        if let Some(key) = next {
            let shift = Some(f32::from(key) - note.center);
            doc.change(
                index,
                NoteChange {
                    shift,
                    ..NoteChange::default()
                },
            )?;
        }
    }
    Ok(())
}

/// Moves `notes` an octave up or down.
pub(super) fn octave_notes(
    doc: &mut PitchDoc,
    notes: &BTreeSet<usize>,
    up: bool,
) -> Result<(), PitchError> {
    let by = if up { OCTAVE } else { -OCTAVE };
    change_notes(doc, notes, |doc, index| NoteChange {
        shift: doc.notes.get(index).map(|note| note.shift + by),
        ..NoteChange::default()
    })
}

/// Makes the change `make` gives for each of `notes`.
pub(super) fn change_notes(
    doc: &mut PitchDoc,
    notes: &BTreeSet<usize>,
    make: impl Fn(&PitchDoc, usize) -> NoteChange,
) -> Result<(), PitchError> {
    for &index in notes {
        let change = make(doc, index);
        doc.change(index, change)?;
    }
    Ok(())
}

/// Moves one end of a note to `frame` of the result, or as near as its
/// neighbours allow.
pub(super) fn stretch_note(
    doc: &mut PitchDoc,
    index: usize,
    edge: Edge,
    frame: usize,
) -> Result<(), PitchError> {
    let min = doc.min_frames();
    let Some(note) = doc.notes.get(index) else {
        return Err(PitchError::NoNote(index, doc.notes.len()));
    };
    let (start, end) = (note.out_start, note.out_end);
    match edge {
        Edge::Start => {
            let before = index.checked_sub(1).map(|at| &doc.notes[at]);
            let low = before.map_or(0, |before| {
                if before.out_end == start {
                    before.out_start + min
                } else {
                    before.out_end
                }
            });
            let high = end.saturating_sub(min).max(low);
            doc.stretch(index, frame.clamp(low, high), end)
        }
        Edge::End => {
            let after = doc.notes.get(index + 1);
            let high = after.map_or(doc.track.frames.max(end) * 2, |after| {
                if after.out_start == end {
                    after.out_end.saturating_sub(min)
                } else {
                    after.out_start
                }
            });
            let low = (start + min).min(high);
            doc.stretch(index, start, frame.clamp(low, high))
        }
    }
}
