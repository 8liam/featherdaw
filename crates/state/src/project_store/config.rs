//! Project store constants.

pub(crate) const UNDO_HINT: &str = "Undo:";
pub(crate) const REDO_HINT: &str = "Redo:";
pub(crate) const MISSING_SAMPLES_HINT: &str = "Missing samples";
/// Length of a new automation clip, in bars.
pub(crate) const AUTOMATION_CLIP_BARS: u64 = 4;
/// Hint after an automation clip was created.
pub(crate) const AUTOMATION_CREATED_HINT: &str = "Created automation clip";
/// Hint when the control cannot be automated, such as a plugin still loading.
pub(crate) const AUTOMATION_UNAVAILABLE_HINT: &str = "This control cannot be automated yet";
/// Hint while waiting for a hardware control to link.
pub(crate) const LEARN_HINT: &str = "Move a control on your MIDI device to link it";
/// Hint after a controller was linked, before the CC number.
pub(crate) const LINKED_HINT: &str = "Linked controller";
/// Hint when "Link to controller" on the last tweaked control finds none.
pub(crate) const NOTHING_TWEAKED_HINT: &str =
    "Move a control first, then link the last tweaked one";
/// Undo label of a value moved by a linked controller.
pub(crate) const CONTROLLER_MOVE_LABEL: &str = "Controller move";
/// Changes from one controller closer together than this are one undo step.
pub(crate) const CONTROLLER_BURST: std::time::Duration = std::time::Duration::from_millis(750);
/// Undo label of a score log dump.
pub(crate) const SCORE_DUMP_LABEL: &str = "Dump score log";
/// Seconds in a minute, for the score log window.
pub(crate) const SECONDS_PER_MINUTE: u64 = 60;
/// Name parts of automation clips.
pub(crate) const VOLUME_NAME: &str = "volume";
pub(crate) const PAN_NAME: &str = "pan";
pub(crate) const PITCH_NAME: &str = "pitch";
pub(crate) const TEMPO_NAME: &str = "Tempo";
/// Joins a sending track's name to its destination's in a send source name.
pub(crate) const SEND_NAME: &str = "send to";
pub(crate) const MIX_NAME: &str = "mix";
pub(crate) const ENABLED_NAME: &str = "on/off";
/// How long after a control moves a link its feedback stays quiet, so a
/// motorised fader does not fight the hand.
pub(crate) const LINK_FEEDBACK_HOLD: std::time::Duration = std::time::Duration::from_millis(300);
