//! Live input monitoring: input audio routed into mixer tracks.

use std::fmt;

use crate::config::MAX_MONITOR_ROUTES;

/// Live input samples the audio thread pulls from. Every method must run
/// without blocking or allocating.
pub trait MonitorSource: Send {
    /// Interleaved input channels per frame.
    fn channels(&self) -> usize;
    /// Samples waiting to be read.
    fn available(&self) -> usize;
    /// Copies up to `out.len()` waiting samples into `out`; returns how
    /// many it copied.
    fn read(&mut self, out: &mut [f32]) -> usize;
    /// Drops up to `count` waiting samples, oldest first.
    fn skip(&mut self, count: usize);
}

/// A monitor source moving to or from the audio thread. Compares by identity.
pub struct MonitorInput(pub Box<dyn MonitorSource>);

impl fmt::Debug for MonitorInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MonitorInput")
            .field(&std::ptr::addr_of!(*self.0).cast::<()>())
            .finish()
    }
}

impl PartialEq for MonitorInput {
    /// The same instance.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(&*self.0, &*other.0)
    }
}

/// One input pair heard through a mixer track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRoute {
    /// Mixer track index the input feeds, before its effects.
    pub track: u16,
    /// Stereo input pair: 0 is inputs 1 and 2.
    pub pair: u8,
}

/// Every monitored track, packed at the front.
pub type MonitorRoutes = [Option<MonitorRoute>; MAX_MONITOR_ROUTES];

/// Where the audio thread writes a track it prints while recording. Every
/// method must run without blocking or allocating.
pub trait PrintSink: Send {
    /// Queues interleaved stereo samples; returns how many fit.
    fn push(&mut self, samples: &[f32]) -> usize;
}

/// A mixer track's sound after its effects, captured while recording so a
/// take can keep the effects ("print wet"). Compares by identity.
pub struct PrintCapture {
    /// Mixer track index whose post-effects, pre-fader signal is captured.
    pub track: u16,
    /// Where the samples go.
    pub sink: Box<dyn PrintSink>,
}

impl fmt::Debug for PrintCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrintCapture")
            .field("track", &self.track)
            .field("sink", &std::ptr::addr_of!(*self.sink).cast::<()>())
            .finish()
    }
}

impl PartialEq for PrintCapture {
    /// The same instance.
    fn eq(&self, other: &Self) -> bool {
        self.track == other.track && std::ptr::addr_eq(&*self.sink, &*other.sink)
    }
}
