//! Note events for instruments, and the note offs of scheduled notes.

use studio_plugin::{EventKind, NoteEvent};

use super::rack::ProcessorRack;

/// A scheduled note that has started and not yet ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HeldNote {
    pub(crate) slot: u32,
    pub(crate) key: u8,
    /// Frames from the current segment start until the note off.
    pub(crate) remaining: u64,
}

fn note(key: u8, velocity: f32) -> NoteEvent {
    NoteEvent {
        key,
        velocity,
        channel: 0,
        note_id: None,
    }
}

impl ProcessorRack {
    /// Starts a note at `offset`. With `length`, a note off follows that many
    /// frames later; without, it waits for `note_off` (live notes).
    pub(crate) fn note_on(
        &mut self,
        slot: u32,
        offset: usize,
        key: u8,
        velocity: f32,
        length: Option<u64>,
    ) {
        if let Some(remaining) = length {
            if self.held.len() == self.held.capacity() {
                self.dropped = self.dropped.saturating_add(1);
                return;
            }
            self.held.push(HeldNote {
                slot,
                key,
                remaining,
            });
        }
        self.queue(slot, offset, EventKind::NoteOn(note(key, velocity)));
    }

    /// Ends a live note now.
    pub(crate) fn note_off(&mut self, slot: u32, key: u8) {
        self.queue(slot, 0, EventKind::NoteOff(note(key, 0.0)));
    }

    /// Ends every scheduled note now, for stop and seek.
    pub(crate) fn release_held(&mut self) {
        while let Some(held) = self.held.pop() {
            self.queue(held.slot, 0, EventKind::NoteOff(note(held.key, 0.0)));
        }
    }

    /// Note offs due exactly at the segment start, sent before its note ons.
    pub(crate) fn release_due(&mut self, offset: usize) {
        self.release_within(offset, 0);
    }

    /// Sends the note offs that fall inside a segment and moves the rest on.
    pub(crate) fn advance_held(&mut self, offset: usize, length: usize) {
        self.release_within(offset, length as u64);
        for held in &mut self.held {
            held.remaining = held.remaining.saturating_sub(length as u64);
        }
    }

    /// Releases held notes with `remaining <= limit` (`< limit` when it is
    /// not zero), at `offset + remaining`.
    fn release_within(&mut self, offset: usize, limit: u64) {
        let mut index = 0;
        while index < self.held.len() {
            let held = self.held[index];
            let due = if limit == 0 {
                held.remaining == 0
            } else {
                held.remaining < limit
            };
            if due {
                self.held.swap_remove(index);
                let at = offset + held.remaining as usize;
                self.queue(held.slot, at, EventKind::NoteOff(note(held.key, 0.0)));
            } else {
                index += 1;
            }
        }
    }

    /// Rescales the time left when the tempo changes.
    pub(crate) fn stretch(&mut self, ratio: f64) {
        for held in &mut self.held {
            held.remaining = (held.remaining as f64 * ratio).round() as u64;
        }
    }
}
