//! Teardown shared by the controller and the processor of one instance.
//!
//! The controller owns the `PluginInstance`, the processor the activated
//! audio processor. Deactivating needs both, so the half dropped first parks
//! its part here and the half dropped last deactivates and destroys the
//! plugin. The lock is only taken in `Drop`, never while processing.

use std::sync::{Mutex, PoisonError};

use clack_host::prelude::*;

use crate::ffi::SendInstance;
use crate::host::ClapHost;

#[derive(Default)]
struct Parked {
    instance: Option<SendInstance>,
    stopped: Option<StoppedPluginAudioProcessor<ClapHost>>,
}

/// Shared between both halves of an instance with an `Arc`.
#[derive(Default)]
pub(crate) struct Teardown {
    parked: Mutex<Parked>,
}

impl Teardown {
    /// Called by the controller's `Drop`.
    pub(crate) fn instance_dropped(&self, mut instance: PluginInstance<ClapHost>) {
        let mut parked = self.parked.lock().unwrap_or_else(PoisonError::into_inner);
        match parked.stopped.take() {
            Some(stopped) => {
                drop(parked);
                instance.deactivate(stopped);
            }
            None => parked.instance = Some(SendInstance(instance)),
        }
    }

    /// Called by the processor's `Drop`.
    pub(crate) fn processor_dropped(&self, audio: PluginAudioProcessor<ClapHost>) {
        let stopped = audio.into_stopped();
        let mut parked = self.parked.lock().unwrap_or_else(PoisonError::into_inner);
        match parked.instance.take() {
            Some(SendInstance(mut instance)) => {
                drop(parked);
                instance.deactivate(stopped);
            }
            None => parked.stopped = Some(stopped),
        }
    }
}
