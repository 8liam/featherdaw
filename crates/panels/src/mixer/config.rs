//! Mixer labels and layout constants.

pub(crate) const KEY_CONTEXT: &str = "Mixer";
pub(crate) const BINDING_CONTEXT: &str = "Mixer && !Input";
pub(crate) const STRIP_HEIGHT: f32 = 290.0;
pub(crate) const FADER_GAP: f32 = 4.0;
pub(crate) const STRIP_WIDTH: f32 = 78.0;
pub(crate) const STRIP_TOP: f32 = 38.0;
pub(crate) const FADER_AREA: f32 = 164.0;
pub(crate) const READOUT_HEIGHT: f32 = 14.0;
/// Space between the clip light and the top of the meter.
pub(crate) const CLIP_GAP: f32 = 2.0;
/// Height of the clip light, matching `studio_ui::ClipIndicator`.
pub(crate) const CLIP_HEIGHT: f32 = 6.0;
/// Peaks at or above full scale light the clip indicator.
pub(crate) const CLIP_LEVEL: f32 = 1.0;
/// Opacity of a bypassed effect name.
pub(crate) const BYPASSED_OPACITY: f32 = 0.45;
pub(crate) const ROUTE_MENU_HEIGHT: f32 = 320.0;

pub(crate) const MUTE_LABEL: &str = "Mute";
pub(crate) const SOLO_LABEL: &str = "Solo";
pub(crate) const PAN_LABEL: &str = "Pan";
pub(crate) const NAME_HINT: &str = "Double-click to rename";
pub(crate) const MOVE_LABEL: &str = "Move mixer track";
pub(crate) const LINK_LABEL: &str = "Route selected channels";

pub(crate) const EFFECTS_WIDTH: f32 = 220.0;
pub(crate) const EFFECT_ROW_HEIGHT: f32 = 26.0;
pub(crate) const SLOT_NUMBER_WIDTH: f32 = 12.0;
pub(crate) const EFFECTS_TITLE: &str = "Effects";
pub(crate) const ADD_EFFECT_LABEL: &str = "Add effect";
pub(crate) const EMPTY_SLOT_LABEL: &str = "Empty";
pub(crate) const ENABLED_LABEL: &str = "On";
pub(crate) const BYPASSED_LABEL: &str = "Off";
pub(crate) const BYPASSED_HINT: &str = "Bypassed. Click to turn on.";
pub(crate) const ENABLED_HINT: &str = "On. Click to bypass.";
pub(crate) const VOLUME_LABEL: &str = "Volume";
pub(crate) const PEAK_LABEL: &str = "Peak";
pub(crate) const CLIP_RESET_HINT: &str = "Click to reset.";
pub(crate) const MIX_LABEL: &str = "Mix";
pub(crate) const MOVE_UP_LABEL: &str = "Move up";
pub(crate) const MOVE_DOWN_LABEL: &str = "Move down";
pub(crate) const REMOVE_EFFECT_LABEL: &str = "Remove effect";

pub(crate) const SENDS_TITLE: &str = "Sends";
pub(crate) const NO_SENDS_LABEL: &str = "No sends";
pub(crate) const ADD_SEND_LABEL: &str = "Add send";
pub(crate) const REMOVE_SEND_LABEL: &str = "Remove send";
pub(crate) const SEND_LEVEL_LABEL: &str = "Send level";
pub(crate) const SEND_ARROW: &str = "→";
/// Strip badge on a track that sends elsewhere, followed by the count.
pub(crate) const SENDS_BADGE: &str = "Sends";
/// Strip badge on a track that receives a send from the selected track.
pub(crate) const RECEIVES_BADGE: &str = "From";
pub(crate) const SENDS_BADGE_HINT: &str = "Sends to";
