//! The processor slots and the events queued for them.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use studio_core::{Garbage, MAX_PROCESSORS, ProcessorBox};
use studio_plugin::config::{CHANNELS, MAX_EVENTS_PER_BLOCK};
use studio_plugin::{Event, EventKind, EventList, ParamId, TransportInfo};

use crate::config::{MAX_HELD_NOTES, MAX_PENDING_EVENTS};
use crate::mixer::smoothing::{Smoothed, ramp_frames};
use crate::renderer::renderer::trash::Trash;

use super::notes::{FIRST_SCHEDULED_ID, HeldNote};
use super::run::guarded;

/// An installed processor.
pub(crate) struct Installed {
    pub(crate) processor: ProcessorBox,
    /// Read once at install, so the call is not repeated every block.
    pub(crate) realtime_safe: bool,
    /// Frames of delay reported at install, for delay compensation.
    pub(crate) latency: u32,
    /// Whether it has a sidechain input, read once at install.
    pub(crate) sidechain_input: bool,
    /// Whether it reads forwarded notes, read once at install.
    pub(crate) accepts_notes: bool,
}

pub(super) struct SlotEvents {
    pub(super) live: [bool; 256],
    pub(super) queued: usize,
    reserved: usize,
}

impl Default for SlotEvents {
    fn default() -> Self {
        Self {
            live: [false; 256],
            queued: 0,
            reserved: 0,
        }
    }
}

/// Every engine processor slot, the events waiting for them and the scratch
/// buffers they process in. Allocated once.
pub(crate) struct ProcessorRack {
    pub(crate) slots: Vec<Option<Installed>>,
    /// Events for the current block, tagged with their slot, in send order.
    pub(crate) pending: Vec<(u32, Event)>,
    pub(super) slot_events: Vec<SlotEvents>,
    /// One queue entry reserved for the release of each admitted note.
    reserved: usize,
    /// One processor's events, sorted, while it runs.
    pub(crate) events: EventList,
    /// Note events of instruments whose channel forwards its notes, tagged
    /// with the mixer track they go to, for that track's note-reading
    /// effects in the same block.
    pub(crate) forwarded: Vec<(usize, Event)>,
    /// The mixer track each instrument slot last forwarded its notes to, so
    /// a change or removal can end the notes it left held there.
    pub(crate) note_targets: Vec<Option<usize>>,
    pub(crate) held: Vec<HeldNote>,
    pub(super) next_scheduled_id: u32,
    /// Channel volume and pan of each instrument slot.
    pub(crate) gains: Vec<[Smoothed; CHANNELS]>,
    pub(crate) inputs: [Vec<f32>; CHANNELS],
    pub(crate) outputs: [Vec<f32>; CHANNELS],
    /// The key signal of the effect running now, planar.
    pub(crate) sidechain: [Vec<f32>; CHANNELS],
    pub(crate) silence: Vec<f32>,
    pub(crate) transport: TransportInfo,
    /// Frames the input of the effect about to run trails the song, from
    /// latent effects before it and delay compensation.
    pub(crate) input_late: usize,
    pub(super) sample_rate: u32,
    /// Frames of a gain ramp.
    pub(crate) ramp: u32,
    /// When every processor of this callback must be done waiting.
    pub(crate) deadline: Option<Instant>,
    /// Whether a processor missed `deadline` in this callback.
    pub(crate) missed_deadline: bool,
    /// Events dropped because a queue was full.
    pub(crate) dropped: u64,
    pub(crate) non_finite_output: Arc<AtomicBool>,
    /// Counts installs, removals and latency changes, so the mixer knows when
    /// to work out delay compensation again.
    pub(crate) revision: u64,
}

impl ProcessorRack {
    pub(crate) fn new(sample_rate: u32, max_block: usize) -> Self {
        let buffer = || vec![0.0; max_block];
        Self {
            slots: std::iter::repeat_with(|| None)
                .take(MAX_PROCESSORS)
                .collect(),
            pending: Vec::with_capacity(MAX_PENDING_EVENTS),
            slot_events: (0..MAX_PROCESSORS).map(|_| SlotEvents::default()).collect(),
            reserved: 0,
            events: EventList::new(),
            forwarded: Vec::with_capacity(MAX_PENDING_EVENTS),
            note_targets: vec![None; MAX_PROCESSORS],
            held: Vec::with_capacity(MAX_HELD_NOTES),
            next_scheduled_id: FIRST_SCHEDULED_ID,
            gains: vec![[Smoothed::default(); CHANNELS]; MAX_PROCESSORS],
            inputs: [buffer(), buffer()],
            outputs: [buffer(), buffer()],
            sidechain: [buffer(), buffer()],
            silence: buffer(),
            transport: TransportInfo::default(),
            input_late: 0,
            sample_rate,
            ramp: ramp_frames(sample_rate),
            deadline: None,
            missed_deadline: false,
            dropped: 0,
            non_finite_output: Arc::new(AtomicBool::new(false)),
            revision: 0,
        }
    }

    /// Puts a processor in a slot. Needs `trash.has_room()`.
    pub(crate) fn install(&mut self, slot: u32, processor: ProcessorBox, trash: &mut Trash) {
        let Some(target) = self.slots.get_mut(slot as usize) else {
            trash.discard(Garbage::Processor(processor));
            return;
        };
        let realtime_safe = processor.0.realtime_safe();
        let latency = guarded(realtime_safe, || processor.0.latency());
        let sidechain_input = guarded(realtime_safe, || processor.0.sidechain_input());
        let accepts_notes = guarded(realtime_safe, || processor.0.accepts_notes());
        let old = target.replace(Installed {
            processor,
            realtime_safe,
            latency,
            sidechain_input,
            accepts_notes,
        });
        self.revision = self.revision.wrapping_add(1);
        self.forget(slot);
        if let Some(old) = old {
            trash.discard(Garbage::Processor(old.processor));
        }
    }

    /// Empties a slot. Needs `trash.has_room()`.
    pub(crate) fn remove(&mut self, slot: u32, trash: &mut Trash) {
        let old = self.slots.get_mut(slot as usize).and_then(Option::take);
        self.revision = self.revision.wrapping_add(1);
        self.forget(slot);
        if let Some(old) = old {
            trash.discard(Garbage::Processor(old.processor));
        }
    }

    /// Drops what was queued for a slot's previous processor, and ends the
    /// notes it forwarded.
    fn forget(&mut self, slot: u32) {
        self.retarget_notes(slot, None);
        if let Some(events) = self.slot_events.get_mut(slot as usize) {
            self.reserved -= events.reserved;
            *events = SlotEvents::default();
            self.pending.retain(|(target, _)| *target != slot);
            self.held.retain(|note| note.slot != slot);
        }
    }

    /// Queues an event without using room already promised to note releases.
    pub(crate) fn queue(&mut self, slot: u32, offset: usize, kind: EventKind) {
        self.try_queue(slot, offset, kind, false);
    }

    pub(super) fn try_queue(
        &mut self,
        slot: u32,
        offset: usize,
        kind: EventKind,
        reserve_release: bool,
    ) -> bool {
        let Some(events) = self.slot_events.get_mut(slot as usize) else {
            return false;
        };
        let reserve = usize::from(reserve_release);
        let needed = 1 + reserve;
        if events.queued + events.reserved + needed > MAX_EVENTS_PER_BLOCK
            || self.pending.len() + self.reserved + needed > MAX_PENDING_EVENTS
        {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        events.reserved += reserve;
        self.reserved += reserve;
        events.queued += 1;
        let offset = u32::try_from(offset).unwrap_or(u32::MAX);
        self.pending.push((slot, Event { offset, kind }));
        true
    }

    pub(super) fn queue_release(&mut self, slot: u32, offset: usize, kind: EventKind) {
        self.slot_events[slot as usize].reserved -= 1;
        self.reserved -= 1;
        self.queue(slot, offset, kind);
    }

    /// Points an instrument slot's forwarded notes at `track`. A change ends
    /// the notes still held on the old track's effects.
    pub(crate) fn retarget_notes(&mut self, slot: u32, track: Option<usize>) {
        let Some(current) = self.note_targets.get_mut(slot as usize) else {
            return;
        };
        let previous = std::mem::replace(current, track);
        if let Some(old) = previous
            && previous != track
        {
            let end = Event {
                offset: 0,
                kind: EventKind::AllNotesOff,
            };
            forward(&mut self.forwarded, &mut self.dropped, old, end);
        }
    }

    /// Slots, filled or not.
    pub(crate) fn slot_count(&self) -> u32 {
        self.slot_events.len() as u32
    }

    /// Frames of delay the processor in a slot adds. Empty slots add none.
    pub(crate) fn latency(&self, slot: u32) -> u32 {
        self.slots
            .get(slot as usize)
            .and_then(Option::as_ref)
            .map_or(0, |installed| installed.latency)
    }

    /// Queues a parameter change at the start of the next block.
    pub(crate) fn set_param(&mut self, slot: u32, id: ParamId, value: f64) {
        self.queue(slot, 0, EventKind::Param { id, value });
    }

    /// Sends all-notes-off to every installed processor.
    pub(crate) fn panic(&mut self) {
        self.held.clear();
        for slot in 0..self.slots.len() {
            let events = &mut self.slot_events[slot];
            let reserved = events.reserved;
            events.live.fill(false);
            events.reserved = 0;
            self.reserved -= reserved;
            if self.slots[slot].is_some() {
                self.queue(slot as u32, 0, EventKind::AllNotesOff);
            }
        }
    }
}

/// Queues a note event for the note-reading effects of `track`, or counts
/// it as dropped when the queue is full.
pub(super) fn forward(
    forwarded: &mut Vec<(usize, Event)>,
    dropped: &mut u64,
    track: usize,
    event: Event,
) {
    if forwarded.len() == forwarded.capacity() {
        *dropped = dropped.saturating_add(1);
    } else {
        forwarded.push((track, event));
    }
}
