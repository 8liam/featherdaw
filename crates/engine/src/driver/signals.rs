//! Flags the audio side raises for the UI thread.

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use super::types::{StreamEvent, StreamFault};

/// Message of a panic that carried no text.
const UNKNOWN_PANIC: &str = "unknown error";

/// What the stream reported and the UI thread has not read yet.
#[derive(Default)]
pub struct StreamSignals {
    /// The worst fault, as `StreamFault`; 0 is none.
    fault: AtomicU8,
    rerouted: AtomicBool,
    /// Underruns the device reported.
    xruns: AtomicU32,
    /// What the renderer panicked with. Written once per stream, when it has
    /// already failed.
    panic: Mutex<Option<Box<dyn Any + Send>>>,
}

impl StreamSignals {
    /// Notes a stream event. Never blocks or allocates.
    pub fn report(&self, event: StreamEvent) {
        match event {
            StreamEvent::DeviceLost => self.raise(StreamFault::DeviceLost),
            StreamEvent::FormatChanged => self.raise(StreamFault::FormatChanged),
            StreamEvent::Rerouted => self.rerouted.store(true, Ordering::Release),
            StreamEvent::Xrun => {
                self.xruns.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    fn raise(&self, fault: StreamFault) {
        self.fault.fetch_max(fault as u8, Ordering::AcqRel);
    }

    /// Notes a renderer panic. The payload is kept, not freed, so the audio
    /// thread frees nothing.
    pub(crate) fn panicked(&self, payload: Box<dyn Any + Send>) {
        match self.panic.try_lock() {
            Ok(mut slot) if slot.is_none() => *slot = Some(payload),
            _ => std::mem::forget(payload),
        }
        self.raise(StreamFault::Panicked);
    }

    /// The worst fault since the last call.
    pub fn take_fault(&self) -> Option<StreamFault> {
        let raised = self.fault.swap(0, Ordering::AcqRel);
        [
            StreamFault::FormatChanged,
            StreamFault::Stalled,
            StreamFault::DeviceLost,
            StreamFault::Panicked,
        ]
        .into_iter()
        .find(|fault| *fault as u8 == raised)
    }

    /// Whether the system moved the stream to another device since the last
    /// call.
    pub fn take_rerouted(&self) -> bool {
        self.rerouted.swap(false, Ordering::AcqRel)
    }

    /// What the renderer panicked with.
    pub fn take_panic(&self) -> Option<String> {
        let payload = self
            .panic
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        Some(panic_message(payload.as_ref()))
    }

    /// Underruns the device reported so far.
    pub(crate) fn xruns(&self) -> u32 {
        self.xruns.load(Ordering::Relaxed)
    }
}

/// The text of a panic payload.
pub fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .unwrap_or_else(|| UNKNOWN_PANIC.to_owned())
}
