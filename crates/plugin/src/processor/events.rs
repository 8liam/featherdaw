//! The fixed-capacity event list.

use crate::config::MAX_EVENTS_PER_BLOCK;

use super::types::{Event, EventList};

impl Default for EventList {
    fn default() -> Self {
        Self::new()
    }
}

impl EventList {
    /// An empty list with room for `MAX_EVENTS_PER_BLOCK` events. Allocates.
    pub fn new() -> Self {
        Self {
            events: Vec::with_capacity(MAX_EVENTS_PER_BLOCK),
            dropped: 0,
        }
    }

    /// Inserts an event after every event with the same or an earlier offset.
    /// Returns false, and drops the event, when the list is full.
    pub fn push(&mut self, event: Event) -> bool {
        if self.events.len() == self.events.capacity() {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        let at = self
            .events
            .iter()
            .rposition(|other| other.offset <= event.offset)
            .map_or(0, |index| index + 1);
        self.events.insert(at, event);
        true
    }

    /// The events, sorted by offset.
    pub fn as_slice(&self) -> &[Event] {
        &self.events
    }

    /// Whether there are no events.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Removes every event and keeps the capacity.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    /// Events dropped because the list was full, since creation.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}
