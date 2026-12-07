//! Mixer view state.

use gpui::{Entity, FocusHandle, WeakEntity};
use studio_core::{MixerTrackIndex, StereoPeak};

/// The mixer.
pub struct Mixer {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) selected: MixerTrackIndex,
    pub(crate) all_selected: bool,
    pub(crate) meters: Vec<Entity<TrackMeter>>,
    pub(crate) strips: Vec<Entity<TrackControls>>,
}

pub(crate) struct TrackMeter {
    pub index: MixerTrackIndex,
    pub peak: StereoPeak,
}

pub(crate) struct TrackControls {
    pub index: MixerTrackIndex,
    pub mixer: WeakEntity<Mixer>,
    pub focus: FocusHandle,
    pub chosen: bool,
}
