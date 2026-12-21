//! Audio types.

use std::thread::JoinHandle;

use gpui::Global;
use studio_engine::{AudioEngine, EngineConfig, EngineError, EngineHandle};
use studio_project::AudioSettings;

/// The running stream. Dropping it stops audio.
pub(super) struct Audio {
    pub(super) _engine: Option<AudioEngine>,
    pub(super) settings: AudioSettings,
}

impl Global for Audio {}

/// What opening the output device gives.
pub(super) type Started = Result<(AudioEngine, EngineHandle), EngineError>;

/// An output device being opened. Opening one takes tens of milliseconds
/// on macOS, so it runs on its own thread while the window system starts.
pub(crate) enum PendingAudio {
    /// Opening on a thread.
    Opening(JoinHandle<Started>),
    /// No thread could be started; opens when waited for.
    Inline(EngineConfig),
}
