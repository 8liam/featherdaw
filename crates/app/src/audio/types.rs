//! Audio types.

use gpui::Global;
use studio_engine::AudioEngine;
use studio_project::AudioSettings;

/// The running stream. Dropping it stops audio.
pub(super) struct Audio {
    pub(super) _engine: Option<AudioEngine>,
    pub(super) settings: AudioSettings,
}

impl Global for Audio {}
