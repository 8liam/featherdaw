//! Engine bridge constants.

use std::time::Duration;

/// Largest block the engine renders, which processors are prepared for.
pub(crate) const MAX_BLOCK_FRAMES: usize = studio_engine::config::MAX_BLOCK_FRAMES;
/// Rate reported until the real device rate is known.
pub(crate) const DEFAULT_SAMPLE_RATE: u32 = studio_engine::config::DEFAULT_SAMPLE_RATE;
/// Time between polls while something is playing or sounding, about 60 Hz.
pub(crate) const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(16);
/// Time between polls while nothing sounds. An idle poll draws no frames.
pub(crate) const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Least time between two warnings about dropped commands.
pub(crate) const DROP_WARNING_INTERVAL: Duration = Duration::from_secs(1);
/// A device that asks for no audio this long has stalled. Longer than any
/// device takes to start or to change its buffer size.
pub(crate) const STALL_TIMEOUT: Duration = Duration::from_secs(3);
/// Monitor routes a new engine starts with.
pub(crate) const NO_MONITOR_ROUTES: studio_core::MonitorRoutes =
    [None; studio_core::MAX_MONITOR_ROUTES];
