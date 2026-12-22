//! Audio types.

use std::sync::Arc;
use std::thread::JoinHandle;

use gpui::Global;
use studio_engine::{AudioEngine, EngineConfig, EngineError, OutputBackend, Started};
use studio_project::AudioSettings;

use super::monitor::MonitorOpener;

/// The running stream and how to open the next one. Dropping the engine
/// stops audio.
pub(super) struct Audio {
    pub(super) engine: Option<AudioEngine>,
    pub(super) settings: AudioSettings,
    pub(super) backend: Arc<dyn OutputBackend>,
    pub(super) monitor: MonitorOpener,
}

impl Global for Audio {}

/// What opening the output device gives.
pub(crate) type Opened = Result<Started, EngineError>;

/// An output device being opened. Opening one takes tens of milliseconds
/// on macOS, so it runs on its own thread while the window system starts.
pub(crate) enum PendingAudio {
    /// Opening on a thread.
    Opening(JoinHandle<Opened>),
    /// No thread could be started; opens when waited for.
    Inline(EngineConfig),
}
