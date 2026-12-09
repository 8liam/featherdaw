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
/// Name parts of automation clips.
pub(crate) const VOLUME_NAME: &str = "volume";
pub(crate) const PAN_NAME: &str = "pan";
pub(crate) const PITCH_NAME: &str = "pitch";
pub(crate) const TEMPO_NAME: &str = "Tempo";
