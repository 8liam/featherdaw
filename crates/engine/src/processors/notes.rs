//! Note events for instruments, and the note offs of scheduled notes.

use studio_plugin::{EventKind, NoteEvent, NoteGlide};

use super::rack::ProcessorRack;

/// A scheduled note that has started and not yet ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HeldNote {
    pub(crate) slot: u32,
    pub(crate) note: NoteEvent,
    /// Note-off velocity, 0.0 to 1.0.
    pub(crate) release: f32,
    /// Frames from the current segment start until the note off.
    pub(crate) remaining: u64,
}

// Live ids are MIDI keys, scoped to an instrument slot. Scheduled ids use
// a separate range and are kept within the signed range used by native hosts.
pub(super) const FIRST_SCHEDULED_ID: u32 = 256;

fn note(key: u8, velocity: f32, id: u32) -> NoteEvent {
    NoteEvent {
        key,
        velocity,
        channel: 0,
        note_id: Some(id),
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

impl ProcessorRack {
    /// Starts a note at `offset`. With `length`, a note off with `release`
    /// velocity follows that many frames later; without, it waits for
    /// `note_off` (live notes) and `release` is unused. `glide` and
    /// `fine_pitch` (cents) ride on the note on.
    #[allow(clippy::too_many_arguments, reason = "one note's fields")]
    pub(crate) fn note_on(
        &mut self,
        slot: u32,
        offset: usize,
        key: u8,
        velocity: f32,
        release: f32,
        length: Option<u64>,
        glide: NoteGlide,
        fine_pitch: f32,
    ) {
        let Some(events) = self.slot_events.get(slot as usize) else {
            return;
        };
        let live = usize::from(key);
        if let Some(remaining) = length {
            if self.held.len() == self.held.capacity() {
                self.dropped = self.dropped.saturating_add(1);
                return;
            }
            let id = self.next_scheduled_id;
            let note = note(key, velocity, id);
            let start = NoteEvent {
                glide,
                fine_pitch,
                ..note
            };
            if self.try_queue(slot, offset, EventKind::NoteOn(start), true) {
                self.held.push(HeldNote {
                    slot,
                    note,
                    release,
                    remaining,
                });
                self.next_scheduled_id = if id == i32::MAX as u32 {
                    FIRST_SCHEDULED_ID
                } else {
                    id + 1
                };
            }
        } else {
            let reserve = !events.live[live];
            let note = NoteEvent {
                glide,
                fine_pitch,
                ..note(key, velocity, u32::from(key))
            };
            if self.try_queue(slot, offset, EventKind::NoteOn(note), reserve) {
                self.slot_events[slot as usize].live[live] = true;
            }
        }
    }

    /// Ends a live note now.
    pub(crate) fn note_off(&mut self, slot: u32, key: u8) {
        if let Some(events) = self.slot_events.get_mut(slot as usize)
            && std::mem::take(&mut events.live[usize::from(key)])
        {
            self.queue_release(slot, 0, EventKind::NoteOff(note(key, 0.0, u32::from(key))));
        }
    }

    /// Ends every note of a slot, scheduled and live, at `offset`, for cut
    /// groups and mono.
    pub(crate) fn release_slot(&mut self, slot: u32, offset: usize) {
        let mut index = 0;
        while index < self.held.len() {
            if self.held[index].slot == slot {
                let held = self.held.swap_remove(index);
                self.release_scheduled(held, offset);
            } else {
                index += 1;
            }
        }
        self.release_live_slot(slot, offset);
    }

    /// Whether a slot has a live note that has not been released.
    pub(crate) fn has_live(&self, slot: u32) -> bool {
        self.slot_events
            .get(slot as usize)
            .is_some_and(|events| events.live.contains(&true))
    }

    /// Ends the live notes of a slot at `offset`.
    pub(crate) fn release_live_slot(&mut self, slot: u32, offset: usize) {
        let Some(events) = self.slot_events.get(slot as usize) else {
            return;
        };
        let live = events.live;
        for (key, playing) in live.iter().enumerate() {
            let Ok(key) = u8::try_from(key) else { break };
            if *playing {
                self.slot_events[slot as usize].live[usize::from(key)] = false;
                let id = u32::from(key);
                self.queue_release(slot, offset, EventKind::NoteOff(note(key, 0.0, id)));
            }
        }
    }

    /// Ends every live note now, for stop and pause.
    pub(crate) fn release_live(&mut self) {
        for slot in 0..self.slot_events.len() as u32 {
            self.release_live_slot(slot, 0);
        }
    }

    /// Ends every scheduled note now, for stop and seek.
    pub(crate) fn release_held(&mut self) {
        while let Some(held) = self.held.pop() {
            self.release_scheduled(held, 0);
        }
    }

    fn release_scheduled(&mut self, held: HeldNote, offset: usize) {
        let released = NoteEvent {
            velocity: held.release,
            ..held.note
        };
        self.queue_release(held.slot, offset, EventKind::NoteOff(released));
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
                self.release_scheduled(held, at);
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
