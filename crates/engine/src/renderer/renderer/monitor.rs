//! Live input heard through mixer tracks.

use std::time::Instant;

use studio_core::{
    Garbage, MAX_MONITOR_CHANNELS, MONITOR_MAX_QUEUED_BLOCKS, MonitorInput, MonitorRoutes,
    PrintCapture,
};

use super::Renderer;
use crate::config::OUTPUT_CHANNELS;

/// The live input source and where it goes.
pub(super) struct Monitor {
    pub(super) input: Option<MonitorInput>,
    pub(super) routes: MonitorRoutes,
    /// Interleaved input for one stretch, sized for the largest block.
    pub(super) scratch: Vec<f32>,
    /// Frames that waited in the input ring at the last read: how long ago
    /// the oldest of them arrived.
    pub(super) queued: usize,
    /// The track printed while recording.
    pub(super) print: Option<PrintCapture>,
    /// Frames still to drop before the printed take starts, once the
    /// recording clock runs. `None` until then.
    pub(super) print_skip: Option<usize>,
    /// Frame of the current block where the recording clock started.
    pub(super) print_from: usize,
}

impl Monitor {
    pub(super) fn new(max_block: usize) -> Self {
        Self {
            input: None,
            routes: [None; studio_core::MAX_MONITOR_ROUTES],
            scratch: vec![0.0; max_block * MAX_MONITOR_CHANNELS],
            queued: 0,
            print: None,
            print_skip: None,
            print_from: 0,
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

    pub(super) fn set_print_capture(&mut self, capture: Option<PrintCapture>) {
        self.mixer
            .set_print_track(capture.as_ref().map(|capture| usize::from(capture.track)));
        self.monitor.print_skip = None;
        if let Some(old) = std::mem::replace(&mut self.monitor.print, capture) {
            self.trash.discard(Garbage::Print(old));
        }
    }

    /// Starts the printed take at `offset` of the block heard at `playback`
    /// once the recording clock runs. The take drops what came in before
    /// the first transport frame was heard: the track's effect latency,
    /// the master's latency, the time the input waited in the ring and the
    /// time until the block plays.
    pub(super) fn start_print(&mut self, offset: usize, playback: Instant) {
        let started = self
            .recording
            .as_ref()
            .is_some_and(|recording| recording.started_at.is_some());
        let Some(capture) = self.monitor.print.as_ref() else {
            return;
        };
        if !started || self.monitor.print_skip.is_some() {
            return;
        }
        let track = usize::from(capture.track);
        let lead = playback
            .saturating_duration_since(Instant::now())
            .as_secs_f64()
            * f64::from(self.sample_rate);
        let skip = self.mixer.effect_latency(track, &self.processors)
            + self.mixer.latency()
            + self.monitor.queued
            + lead.round() as usize;
        self.monitor.print_skip = Some(skip);
        self.monitor.print_from = offset;
    }

    /// Hands the printed track's `frames` from `offset` to the sink.
    pub(super) fn push_print(&mut self, offset: usize, frames: usize) {
        if self.recording.is_none() {
            return;
        }
        let (Some(capture), Some(skip)) = (
            self.monitor.print.as_mut(),
            self.monitor.print_skip.as_mut(),
        ) else {
            return;
        };
        let start = self.monitor.print_from.max(offset).min(offset + frames);
        let available = offset + frames - start;
        let dropped = (*skip).min(available);
        *skip -= dropped;
        let first = start + dropped;
        let samples = self.mixer.printed(first, offset + frames - first);
        capture.sink.push(samples);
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
        let mut available = source.available();
        if available > wanted * MONITOR_MAX_QUEUED_BLOCKS {
            source.skip(available - wanted);
            available = wanted;
        }
        self.monitor.queued = available / channels;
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
