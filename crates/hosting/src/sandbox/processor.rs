//! The audio-thread half in the app: posts each block to the helper and waits
//! for it. It never allocates or locks, and it stops waiting when the helper
//! is late, so a broken plugin costs silence and never the app's audio.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use studio_plugin::{Event, EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};

use super::config::{KEPT_EVENTS, OFFLINE_WAIT, RING_BLOCKS, WAIT_SHARE};
use super::shared::{Shared, WireEvent};

/// Fixed facts the helper reported.
#[derive(Debug, Clone, Copy)]
pub(super) struct Buses {
    pub(super) sidechain_input: bool,
    pub(super) accepts_notes: bool,
}

pub(super) struct SandboxProcessor {
    shared: Arc<Shared>,
    /// Set once the helper ended or hung.
    dead: Arc<AtomicBool>,
    setup: ProcessSetup,
    buses: Buses,
    /// Number of the last posted block.
    posted: u64,
    /// Events for the next block that gets posted. Never grows.
    kept: Vec<WireEvent>,
    reset: bool,
    offline: bool,
    /// When the host needs the next block, if it said so.
    deadline: Option<Instant>,
    /// Whether the last block came too late.
    late: bool,
}

impl SandboxProcessor {
    pub(super) fn new(
        shared: Arc<Shared>,
        dead: Arc<AtomicBool>,
        setup: ProcessSetup,
        buses: Buses,
    ) -> Self {
        Self {
            shared,
            dead,
            setup,
            buses,
            posted: 0,
            kept: Vec::with_capacity(KEPT_EVENTS),
            reset: false,
            offline: false,
            deadline: None,
            late: false,
        }
    }

    fn keep(&mut self, event: WireEvent) {
        if self.kept.len() < self.kept.capacity() {
            self.kept.push(event.at_start());
        }
    }

    /// When to give up on a block of `frames` that starts now.
    fn give_up_at(&self, frames: usize) -> Instant {
        let now = Instant::now();
        if self.offline {
            return now + OFFLINE_WAIT;
        }
        self.deadline.unwrap_or_else(|| {
            let rate = f64::from(self.setup.sample_rate.max(1));
            now + Duration::from_secs_f64(frames as f64 / rate * WAIT_SHARE)
        })
    }

    /// Waits for the last posted block. Returns false when the helper is late
    /// or gone.
    fn wait(&self, frames: usize) -> bool {
        let gone = || self.dead.load(Ordering::Acquire);
        let arrived = self
            .shared
            .wait_for_reply(self.posted, self.give_up_at(frames), gone);
        if !arrived && self.offline {
            // A render must not go on with a gap in it.
            self.dead.store(true, Ordering::Release);
        }
        arrived
    }
}

/// Whether a skipped block must still pass the event on. A late note on
/// would sound at the wrong time, but a lost note off would hang a note.
fn must_arrive(event: &Event) -> bool {
    !matches!(event.kind, EventKind::NoteOn(_))
}

fn silence(block: &mut ProcessBlock<'_>) {
    for output in &mut block.outputs {
        output[..block.frames].fill(0.0);
    }
}

impl Processor for SandboxProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) {
        if *setup != self.setup {
            tracing::warn!(?setup, created = ?self.setup, "a sandboxed plugin runs at another setup");
        }
    }

    fn reset(&mut self) {
        self.reset = true;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.late = false;
        if self.dead.load(Ordering::Acquire) {
            silence(block);
            return;
        }
        let behind = self.posted.saturating_sub(self.shared.replied());
        if behind >= RING_BLOCKS {
            for event in block.events.iter().filter(|event| must_arrive(event)) {
                self.keep(WireEvent::encode(event));
            }
            self.late = true;
            silence(block);
            return;
        }
        let frames = block.frames.min(self.setup.max_block_frames);
        self.posted += 1;
        self.shared
            .post(self.posted, block, frames, &self.kept, self.reset);
        self.kept.clear();
        self.reset = false;
        // Behind already: let the helper catch up instead of waiting again.
        if (behind == 0 || self.offline) && self.wait(frames) {
            self.shared
                .read_output(self.posted, &mut block.outputs, frames);
        } else {
            self.late = true;
            silence(block);
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        self.keep(WireEvent::encode(&Event {
            offset: 0,
            kind: EventKind::Param { id, value },
        }));
    }

    fn latency(&self) -> u32 {
        self.shared.latency()
    }

    fn sidechain_input(&self) -> bool {
        self.buses.sidechain_input
    }

    fn accepts_notes(&self) -> bool {
        self.buses.accepts_notes
    }

    fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    fn missed_deadline(&self) -> bool {
        self.late
    }

    fn set_offline(&mut self) {
        self.offline = true;
    }
}
