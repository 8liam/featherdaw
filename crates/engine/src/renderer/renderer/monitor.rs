//! Live input heard through mixer tracks.

use studio_core::{
    Garbage, MAX_MONITOR_CHANNELS, MONITOR_MAX_QUEUED_BLOCKS, MonitorInput, MonitorRoutes,
};

use super::Renderer;
use crate::config::OUTPUT_CHANNELS;

/// The live input source and where it goes.
pub(super) struct Monitor {
    pub(super) input: Option<MonitorInput>,
    pub(super) routes: MonitorRoutes,
    /// Interleaved input for one stretch, sized for the largest block.
    pub(super) scratch: Vec<f32>,
}

impl Monitor {
    pub(super) fn new(max_block: usize) -> Self {
        Self {
            input: None,
            routes: [None; studio_core::MAX_MONITOR_ROUTES],
            scratch: vec![0.0; max_block * MAX_MONITOR_CHANNELS],
        }
    }
}

impl Renderer {
    pub(super) fn set_monitor_input(&mut self, input: Option<MonitorInput>) {
        if let Some(old) = std::mem::replace(&mut self.monitor.input, input) {
            self.trash.discard(Garbage::Monitor(old));
        }
    }

    pub(super) fn set_monitor_routes(&mut self, routes: MonitorRoutes) {
        self.monitor.routes = routes;
    }

    /// Adds `frames` of live input to every monitoring track's bus, before
    /// its effects. Input queued beyond a couple of blocks is dropped so
    /// the delay stays short.
    pub(super) fn add_monitor(&mut self, offset: usize, frames: usize) {
        let Some(input) = self.monitor.input.as_mut() else {
            return;
        };
        let source = &mut input.0;
        let channels = source.channels().clamp(1, MAX_MONITOR_CHANNELS);
        let wanted = frames * channels;
        let available = source.available();
        if available > wanted * MONITOR_MAX_QUEUED_BLOCKS {
            source.skip(available - wanted);
        }
        let scratch = &mut self.monitor.scratch[..wanted];
        let read = source.read(scratch);
        scratch[read..].fill(0.0);
        for route in self.monitor.routes.iter().map_while(|route| *route) {
            let track = self.mixer.bus_index(route.track);
            if track != usize::from(route.track) {
                continue;
            }
            let left = usize::from(route.pair) * 2;
            if left >= channels {
                continue;
            }
            let right = if left + 1 < channels { left + 1 } else { left };
            let bus = self.mixer.bus(track, offset, frames);
            for (frame, input) in bus
                .as_chunks_mut::<OUTPUT_CHANNELS>()
                .0
                .iter_mut()
                .zip(self.monitor.scratch.chunks_exact(channels))
            {
                frame[0] += input[left];
                frame[1] += input[right];
            }
        }
    }
}
