//! Handing memory back to the UI thread.

use studio_core::Garbage;

use crate::config::GARBAGE_HOLD_SLOTS;

/// The garbage ring plus a few slots for when it is full. Nothing is ever
/// dropped here.
pub(crate) struct Trash {
    ring: rtrb::Producer<Garbage>,
    held: [Option<Garbage>; GARBAGE_HOLD_SLOTS],
}

impl Trash {
    pub(crate) fn new(ring: rtrb::Producer<Garbage>) -> Self {
        Self {
            ring,
            held: std::array::from_fn(|_| None),
        }
    }

    /// Whether one more item can be taken. Check before creating garbage.
    pub(crate) fn has_room(&self) -> bool {
        self.ring.slots() > 0 || self.held.iter().any(Option::is_none)
    }

    /// Takes ownership of `garbage`. Call only after `has_room`.
    pub(crate) fn discard(&mut self, garbage: Garbage) {
        let Err(rtrb::PushError::Full(garbage)) = self.ring.push(garbage) else {
            return;
        };
        match self.held.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => *slot = Some(garbage),
            // Unreachable after `has_room`. Leaking beats freeing here.
            None => std::mem::forget(garbage),
        }
    }

    /// Moves held items into the ring as space appears.
    pub(crate) fn flush(&mut self) {
        for slot in &mut self.held {
            if self.ring.slots() == 0 {
                return;
            }
            if let Some(garbage) = slot.take()
                && let Err(rtrb::PushError::Full(garbage)) = self.ring.push(garbage)
            {
                *slot = Some(garbage);
            }
        }
    }
}
