//! Mixer view state.

use gpui::component::input::InputState;
use gpui::{Entity, FocusHandle, Subscription, WeakEntity};
use studio_core::{MixerTrackIndex, StereoPeak};

/// The mixer.
pub struct Mixer {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) selected: MixerTrackIndex,
    pub(crate) all_selected: bool,
    pub(crate) meters: Vec<Entity<TrackMeter>>,
    pub(crate) strips: Vec<Entity<TrackControls>>,
    /// The "C" strip, docked left, that follows the selected track.
    pub(crate) current_strip: Entity<TrackControls>,
    pub(crate) current_meter: Entity<TrackMeter>,
}

pub(crate) struct TrackMeter {
    pub index: MixerTrackIndex,
    pub peak: StereoPeak,
    /// Highest level since the last reset, linear.
    pub max_peak: f32,
    /// Latched once a peak reaches full scale.
    pub clipped: bool,
}

pub(crate) struct TrackControls {
    pub index: MixerTrackIndex,
    pub mixer: WeakEntity<Mixer>,
    pub focus: FocusHandle,
    pub chosen: bool,
    /// Whether this is the docked "C" strip that follows the selection.
    pub current: bool,
    /// The mixer's selected track, for the send switch.
    pub selected: MixerTrackIndex,
    /// Gain shown while the fader is dragged, before it is committed.
    pub live_volume: Option<f32>,
    /// The inline name field while renaming.
    pub rename: Option<(Entity<InputState>, Subscription)>,
}
