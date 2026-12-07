//! Audio types.

use gpui::Global;
use studio_engine::{AudioEngine, EngineConfig};

/// The running stream. Dropping it stops audio.
pub(super) struct Audio {
    pub(super) _engine: Option<AudioEngine>,
    pub(super) config: EngineConfig,
}

impl Global for Audio {}
