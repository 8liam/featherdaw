//! The processor slots and the events queued for them.

use studio_core::{Garbage, MAX_PROCESSORS, ProcessorBox};
use studio_plugin::config::CHANNELS;
use studio_plugin::{Event, EventKind, EventList, ParamId, TransportInfo};

use crate::config::{MAX_HELD_NOTES, MAX_PENDING_EVENTS};
use crate::mixer::smoothing::{Smoothed, ramp_frames};
use crate::renderer::renderer::trash::Trash;

use super::notes::{FIRST_SCHEDULED_ID, HeldNote};

/// An installed processor.
pub(crate) struct Installed {
    pub(crate) processor: ProcessorBox,
    /// Read once at install, so the call is not repeated every block.
    pub(crate) realtime_safe: bool,
}

/// Every engine processor slot, the events waiting for them and the scratch
/// buffers they process in. Allocated once.
pub(crate) struct ProcessorRack {
    pub(crate) slots: Vec<Option<Installed>>,
    /// Events for the current block, tagged with their slot, in send order.
    pub(crate) pending: Vec<(u32, Event)>,
    /// One processor's events, sorted, while it runs.
    pub(crate) events: EventList,
    pub(crate) held: Vec<HeldNote>,
    pub(super) next_scheduled_id: u32,
    /// Channel volume and pan of each instrument slot.
    pub(crate) gains: Vec<[Smoothed; CHANNELS]>,
    pub(crate) inputs: [Vec<f32>; CHANNELS],
    pub(crate) outputs: [Vec<f32>; CHANNELS],
    pub(crate) silence: Vec<f32>,
    pub(crate) transport: TransportInfo,
    /// Frames of a gain ramp.
    pub(crate) ramp: u32,
    /// Events dropped because a queue was full.
    pub(crate) dropped: u64,
}

impl ProcessorRack {
    pub(crate) fn new(sample_rate: u32, max_block: usize) -> Self {
        let buffer = || vec![0.0; max_block];
        Self {
            slots: std::iter::repeat_with(|| None)
                .take(MAX_PROCESSORS)
                .collect(),
            pending: Vec::with_capacity(MAX_PENDING_EVENTS),
            events: EventList::new(),
            held: Vec::with_capacity(MAX_HELD_NOTES),
            next_scheduled_id: FIRST_SCHEDULED_ID,
            gains: vec![[Smoothed::default(); CHANNELS]; MAX_PROCESSORS],
            inputs: [buffer(), buffer()],
            outputs: [buffer(), buffer()],
            silence: buffer(),
            transport: TransportInfo::default(),
            ramp: ramp_frames(sample_rate),
            dropped: 0,
        }
    }

    /// Puts a processor in a slot. Needs `trash.has_room()`.
    pub(crate) fn install(&mut self, slot: u32, processor: ProcessorBox, trash: &mut Trash) {
        let Some(target) = self.slots.get_mut(slot as usize) else {
            trash.discard(Garbage::Processor(processor));
            return;
        };
        let realtime_safe = processor.0.realtime_safe();
        let old = target.replace(Installed {
            processor,
            realtime_safe,
        });
        self.forget(slot);
        if let Some(old) = old {
            trash.discard(Garbage::Processor(old.processor));
        }
    }

    /// Empties a slot. Needs `trash.has_room()`.
    pub(crate) fn remove(&mut self, slot: u32, trash: &mut Trash) {
        let old = self.slots.get_mut(slot as usize).and_then(Option::take);
        self.forget(slot);
        if let Some(old) = old {
            trash.discard(Garbage::Processor(old.processor));
        }
    }

    /// Drops what was queued for a slot's previous processor.
    fn forget(&mut self, slot: u32) {
        self.pending.retain(|(target, _)| *target != slot);
        self.held.retain(|note| note.slot != slot);
    }

    /// Queues an event for the current block. Dropped when the queue is full.
    pub(crate) fn queue(&mut self, slot: u32, offset: usize, kind: EventKind) {
        if self.pending.len() == self.pending.capacity() {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        let offset = u32::try_from(offset).unwrap_or(u32::MAX);
        self.pending.push((slot, Event { offset, kind }));
    }

    /// Queues a parameter change at the start of the next block.
    pub(crate) fn set_param(&mut self, slot: u32, id: ParamId, value: f64) {
        self.queue(slot, 0, EventKind::Param { id, value });
    }

    /// Sends all-notes-off to every installed processor.
    pub(crate) fn panic(&mut self) {
        self.held.clear();
        for slot in 0..self.slots.len() {
            if self.slots[slot].is_some() {
                self.queue(slot as u32, 0, EventKind::AllNotesOff);
            }
        }
    }
}
