//! Mixer view state.

use gpui::{Entity, FocusHandle};
use studio_core::{MixerTrackIndex, StereoPeak};

/// The mixer.
pub struct Mixer {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) selected: MixerTrackIndex,
    pub(crate) all_selected: bool,
    pub(crate) meters: Vec<Entity<TrackMeter>>,
}

pub(crate) struct TrackMeter {
    pub index: MixerTrackIndex,
    pub peak: StereoPeak,
}
