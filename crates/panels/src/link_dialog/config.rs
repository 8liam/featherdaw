//! "Link to controller" dialog labels and dimensions.

use studio_core::{EncoderMode, LinkCurve, LinkSource};

/// Dialog width in pixels.
pub(super) const DIALOG_WIDTH: f32 = 420.0;
/// Links list width in pixels.
pub(super) const LIST_WIDTH: f32 = 520.0;
/// Gap between rows and controls.
pub(super) const GAP: f32 = 8.0;
/// Gap between a control and its caption.
pub(super) const CAPTION_GAP: f32 = 2.0;
/// Width of the source column of the links list.
pub(super) const SOURCE_WIDTH: f32 = 120.0;
/// Characters shown by the LCDs.
pub(super) const LCD_CHARS: usize = 4;
/// Highest controller number or key.
pub(super) const NUMBER_MAX: i32 = 127;
/// Number of MIDI channels; the step before channel 1 is omni.
pub(super) const CHANNELS: i32 = 16;

pub(super) const TITLE: &str = "Remote control settings";
pub(super) const LIST_TITLE: &str = "Controller links";
pub(super) const AUTO_DETECT: &str = "Auto detect";
pub(super) const AUTO_DETECT_HINT: &str = "Move a control on your MIDI device to pick it";
pub(super) const WAITING: &str = "Move a control on your MIDI device";
pub(super) const CHANNEL: &str = "Chan";
pub(super) const CHANNEL_HINT: &str = "MIDI channel; omni listens on every channel";
pub(super) const OMNI: &str = "Omni";
pub(super) const NUMBER: &str = "Ctrl";
pub(super) const NUMBER_HINT: &str = "Controller number or key";
pub(super) const MIN: &str = "Min";
pub(super) const MAX: &str = "Max";
pub(super) const FEEDBACK: &str = "Feedback";
pub(super) const FEEDBACK_HINT: &str =
    "Send the value back to the controller so motorised faders and LED rings follow";
pub(super) const PICKUP: &str = "Pickup";
pub(super) const PICKUP_HINT: &str =
    "Soft takeover: move the value only after the control reaches it";
pub(super) const ACCEPT: &str = "Accept";
pub(super) const ACCEPT_GLOBAL: &str = "Accept as global";
pub(super) const ACCEPT_GLOBAL_HINT: &str = "Keep the link in every project";
pub(super) const CANCEL: &str = "Cancel";
pub(super) const EDIT: &str = "Edit";
pub(super) const REMOVE: &str = "Remove";
pub(super) const NO_LINKS: &str =
    "No controller links. Right-click a knob and pick Link to controller.";
pub(super) const PROJECT_SCOPE: &str = "Project";
pub(super) const GLOBAL_SCOPE: &str = "Global";
pub(super) const GONE: &str = "(gone)";
pub(super) const PLAY: &str = "Play";
pub(super) const STOP: &str = "Stop";
pub(super) const RECORD: &str = "Record";
pub(super) const SEND: &str = "send to";
pub(super) const TRACK: &str = "Insert";
pub(super) const MASTER: &str = "Master";

/// Message kinds in the order the source button steps through them.
pub(super) const SOURCES: [(LinkSource, &str); 3] = [
    (LinkSource::Cc, "CC"),
    (LinkSource::Note, "Note"),
    (LinkSource::PitchBend, "Pitch bend"),
];

/// Mapping formulas in the order the curve button steps through them.
pub(super) const CURVES: [(LinkCurve, &str); 4] = [
    (LinkCurve::Linear, "Linear"),
    (LinkCurve::Inverted, "Inverted"),
    (LinkCurve::Log, "Log"),
    (LinkCurve::InvertedLog, "Inverted log"),
];

/// Encoder codes in the order the encoder button steps through them.
pub(super) const ENCODERS: [(EncoderMode, &str); 4] = [
    (EncoderMode::Absolute, "Absolute"),
    (EncoderMode::TwosComplement, "Relative (2's comp.)"),
    (EncoderMode::SignMagnitude, "Relative (sign bit)"),
    (EncoderMode::BinaryOffset, "Relative (offset 64)"),
];
