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
/// Message of `EngineEvent::DeviceError`.
pub(crate) const DEVICE_ERROR_MESSAGE: &str = "The audio device stopped working.";
/// Monitor routes a new engine starts with.
pub(crate) const NO_MONITOR_ROUTES: studio_core::MonitorRoutes =
    [None; studio_core::MAX_MONITOR_ROUTES];

/// Shown while a launch slot waits for a MIDI key.
pub(crate) const LAUNCH_LEARN_HINT: &str = "Press a MIDI key to launch this slot with it.";
/// Shown once the key is set.
pub(crate) const KEY_LEARNED_HINT: &str = "MIDI key set.";
