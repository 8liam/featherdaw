//! Mixer labels and layout constants.

pub(crate) const KEY_CONTEXT: &str = "Mixer";
pub(crate) const BINDING_CONTEXT: &str = "Mixer && !Input";

// Strip, top to bottom: number cell, name, peak meter, mute LED, pan, fader,
// readout, send switch.
pub(crate) const STRIP_WIDTH: f32 = 56.0;
pub(crate) const NUMBER_HEIGHT: f32 = 16.0;
pub(crate) const NAME_HEIGHT: f32 = 18.0;
/// Space above and below the peak meter.
pub(crate) const METER_PAD: f32 = 4.0;
/// Length of the peak meter bars.
pub(crate) const METER_LENGTH: f32 = 56.0;
pub(crate) const LED_ROW_HEIGHT: f32 = 16.0;
pub(crate) const MUTE_SIZE: f32 = 10.0;
pub(crate) const SOLO_RING: f32 = 2.0;
pub(crate) const PAN_ROW_HEIGHT: f32 = 26.0;
/// Room around the theme fader height.
pub(crate) const FADER_PAD: f32 = 8.0;
pub(crate) const READOUT_HEIGHT: f32 = 14.0;
pub(crate) const SEND_ROW_HEIGHT: f32 = 18.0;
pub(crate) const SEND_SIZE: f32 = 14.0;
pub(crate) const SEND_CORNER: f32 = 2.0;
/// Gap between the send switch edge and its painted arrowhead.
pub(crate) const SEND_ARROW_INSET: f32 = 3.5;
/// Opacity of a send switch that cannot be used.
pub(crate) const BLOCKED_OPACITY: f32 = 0.3;
/// Space between the clip light and the top of the meter.
pub(crate) const CLIP_GAP: f32 = 2.0;
/// Height of the clip light, matching `studio_ui::ClipIndicator`.
pub(crate) const CLIP_HEIGHT: f32 = 6.0;
/// Peaks at or above full scale light the clip indicator.
pub(crate) const CLIP_LEVEL: f32 = 1.0;
/// Width of the gap between the master and current dock and the inserts.
pub(crate) const DOCK_GAP: f32 = 4.0;
pub(crate) const ROUTE_MENU_HEIGHT: f32 = 320.0;

pub(crate) const MASTER_CELL: &str = "M";
pub(crate) const CURRENT_CELL: &str = "C";
pub(crate) const UNMUTED_HINT: &str = "On. Click to mute, right-click to solo.";
pub(crate) const MUTED_HINT: &str = "Muted. Click to unmute, right-click to solo.";
pub(crate) const SOLOED_HINT: &str = "Solo. Right-click to end solo.";
pub(crate) const SEND_HINT: &str = "Send the selected track here";
pub(crate) const SENDING_HINT: &str = "Sending from the selected track. Click to remove.";
pub(crate) const SEND_BLOCKED_HINT: &str = "A send here would make a loop.";
pub(crate) const PAN_LABEL: &str = "Pan";
pub(crate) const NAME_HINT: &str = "Double-click to rename";
pub(crate) const MOVE_LABEL: &str = "Move mixer track";
pub(crate) const LINK_LABEL: &str = "Route selected channels";

// Title bar header.
pub(crate) const MIXER_TITLE: &str = "Mixer";
pub(crate) const TITLE_SEPARATOR: &str = " - ";
pub(crate) const MIXER_MENU: &str = "Mixer menu";
pub(crate) const MENU_RENAME: &str = "Rename track";
pub(crate) const MENU_SOLO: &str = "Solo track";
pub(crate) const MENU_LINK: &str = "Route selected channels to this track";
pub(crate) const MENU_MOVE_LEFT: &str = "Move track left";
pub(crate) const MENU_MOVE_RIGHT: &str = "Move track right";
pub(crate) const MENU_SELECT_ALL: &str = "Select all tracks";
pub(crate) const HEADER_BUTTON_SIZE: f32 = 18.0;
pub(crate) const HEADER_GLYPH_SIZE: f32 = 11.0;

// Track inspector.
pub(crate) const EFFECTS_WIDTH: f32 = 220.0;
pub(crate) const SLOT_HEIGHT: f32 = 22.0;
pub(crate) const SLOT_GAP: f32 = 4.0;
pub(crate) const SLOT_LED_SIZE: f32 = 8.0;
pub(crate) const SLOT_MENU_SIZE: f32 = 16.0;
pub(crate) const SLOT_GLYPH_SIZE: f32 = 9.0;
/// Opacity of a bypassed effect name.
pub(crate) const BYPASSED_OPACITY: f32 = 0.45;
pub(crate) const EFFECT_ROW_HEIGHT: f32 = 26.0;
pub(crate) const SLOT_PREFIX: &str = "Slot";
pub(crate) const SLOT_MENU: &str = "Slot menu";
pub(crate) const OPEN_EDITOR_LABEL: &str = "Open editor";
pub(crate) const BYPASSED_HINT: &str = "Bypassed. Click to turn on.";
pub(crate) const ENABLED_HINT: &str = "On. Click to bypass.";
pub(crate) const OUTPUT_LABEL: &str = "Output";
pub(crate) const MASTER_OUTPUT: &str = "Master output";
pub(crate) const ROUTE_HINT: &str = "Route track";
pub(crate) const ROUTE_PREFIX: &str = "To";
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
