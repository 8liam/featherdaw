//! The audio-thread half in the app: posts each block to the helper and waits
//! for it. It never allocates or locks, and it stops waiting when the helper
//! is late, so a broken plugin costs silence and never the app's audio.

use std::io::{PipeWriter, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use studio_plugin::{Event, EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};

use super::config::{
    KEPT_EVENTS, MIN_WAIT, OFFLINE_SLEEP, OFFLINE_SPIN, OFFLINE_WAIT, RING_BLOCKS, SPINS,
};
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
    /// One byte per block wakes the helper's audio thread. Closing it ends
    /// that thread.
    wake: PipeWriter,
    setup: ProcessSetup,
    buses: Buses,
    /// Number of the last posted block.
    posted: u64,
    /// Events for the next block that gets posted. Never grows.
    kept: Vec<WireEvent>,
    reset: bool,
    offline: bool,
}

impl SandboxProcessor {
    pub(super) fn new(
        shared: Arc<Shared>,
        dead: Arc<AtomicBool>,
        wake: PipeWriter,
        setup: ProcessSetup,
        buses: Buses,
    ) -> Self {
        Self {
            shared,
            dead,
            wake,
            setup,
            buses,
            posted: 0,
            kept: Vec::with_capacity(KEPT_EVENTS),
            reset: false,
            offline: false,
        }
    }

    fn keep(&mut self, event: WireEvent) {
        if self.kept.len() < self.kept.capacity() {
            self.kept.push(event.at_start());
        }
    }

    /// How long a block of `frames` may take.
    fn patience(&self, frames: usize) -> Duration {
        if self.offline {
            return OFFLINE_WAIT;
        }
        let rate = f64::from(self.setup.sample_rate.max(1));
        Duration::from_secs_f64(frames as f64 / rate).max(MIN_WAIT)
    }

    /// Waits for the last posted block. Returns false when the helper is late
    /// or gone.
    fn wait(&self, frames: usize) -> bool {
        let patience = self.patience(frames);
        let started = Instant::now();
        loop {
            for _ in 0..SPINS {
                if self.shared.replied() >= self.posted {
                    return true;
                }
                std::hint::spin_loop();
            }
            let waited = started.elapsed();
            if waited > patience || self.dead.load(Ordering::Acquire) {
                if self.offline {
                    // A render must not go on with a gap in it.
                    self.dead.store(true, Ordering::Release);
                }
                return false;
            }
            if self.offline && waited > OFFLINE_SPIN {
                std::thread::sleep(OFFLINE_SLEEP);
            } else {
                std::thread::yield_now();
            }
        }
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
        if self.dead.load(Ordering::Acquire) {
            silence(block);
            return;
        }
        let behind = self.posted.saturating_sub(self.shared.replied());
        if behind >= RING_BLOCKS {
            for event in block.events.iter().filter(|event| must_arrive(event)) {
                self.keep(WireEvent::encode(event));
            }
            silence(block);
            return;
        }
        let frames = block.frames.min(self.setup.max_block_frames);
        self.posted += 1;
        self.shared
            .post(self.posted, block, frames, &self.kept, self.reset);
        self.kept.clear();
        self.reset = false;
        // A full pipe means the helper has wakeups left to read.
        let _ = self.wake.write(&[0]);
        // Behind already: let the helper catch up instead of waiting again.
        if (behind == 0 || self.offline) && self.wait(frames) {
            self.shared
                .read_output(self.posted, &mut block.outputs, frames);
        } else {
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

    fn set_offline(&mut self) {
        self.offline = true;
    }
}
