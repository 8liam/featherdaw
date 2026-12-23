//! Mixer view state.

use std::cell::Cell;
use std::rc::Rc;

use gpui::component::input::InputState;
use gpui::{Entity, FocusHandle, Pixels, Subscription, WeakEntity};
use studio_core::{EffectSlotId, MixerTrackIndex, StereoPeak};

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
    /// Whether the track inspector (effect slots, output, sends) is shown.
    pub(crate) inspector_visible: bool,
    /// The effect slot whose name is being edited.
    pub(crate) slot_rename: Option<SlotRename>,
    /// The inspector, drawn from its cache while no slot is being renamed.
    pub(crate) inspector: Entity<Inspector>,
    /// Height added to every fader so the strips fill a tall panel, as FL
    /// stretches its faders when the mixer is maximized.
    pub(crate) fader_stretch: Pixels,
    /// Scroll position of the insert strips.
    pub(crate) scroll: gpui::ScrollHandle,
    /// Master loudness, shown above the inspector.
    pub(crate) loudness: Entity<LoudnessReadout>,
    /// Width of every strip, from `STRIP_WIDTHS`.
    pub(crate) strip_width: Pixels,
}

/// The track inspector as a view of its own, so the frames drawn for meters
/// reuse it. It re-renders on project and registry changes and when the
/// mixer selects another track.
pub(crate) struct Inspector {
    pub index: MixerTrackIndex,
    pub mixer: WeakEntity<Mixer>,
    pub _subscriptions: [Subscription; 2],
}

/// An effect slot's inline name field.
pub(crate) struct SlotRename {
    pub slot: EffectSlotId,
    pub input: Entity<InputState>,
    pub _subscription: Subscription,
}

pub(crate) struct TrackMeter {
    pub index: MixerTrackIndex,
    /// On a docked strip, whose controls Tab reaches. Every meter redraws
    /// each frame, so the others leave the focus handling out.
    pub docked: bool,
    pub reading: MeterReading,
    /// Highest level since the last reset, linear.
    pub max_peak: f32,
    /// Latched once a peak reaches full scale.
    pub clipped: bool,
    /// Counts resets; the meter's peak hold is keyed by it, so a reset
    /// drops the hold too.
    pub resets: usize,
    /// Whether the last draw was on screen. A meter out of view keeps its
    /// readings and leaves out the redraws.
    pub in_view: Rc<Cell<bool>>,
    /// Height added to the meter, which is as long as the fader beside it.
    pub fader_stretch: Pixels,
}

/// The master's momentary loudness, above the inspector.
pub(crate) struct LoudnessReadout {
    pub text: String,
}

/// One engine reading of a mixer track.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct MeterReading {
    pub peak: StereoPeak,
    pub rms: StereoPeak,
    /// Momentary loudness in LUFS, master only.
    pub loudness: Option<f32>,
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
    /// Height added to the fader, from `Mixer::fader_stretch`.
    pub fader_stretch: Pixels,
}
