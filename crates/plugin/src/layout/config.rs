//! Layout constants.

/// Suffixes of the four ADSR parameter names, in order.
pub(super) const ADSR_SUFFIXES: [&str; 4] = ["Attack", "Decay", "Sustain", "Release"];

/// Section of the parameters a layout leaves out, and of an automatic
/// layout's single parameters.
pub(super) const GENERAL_TITLE: &str = "General";
pub(super) const OTHER_TITLE: &str = "Other";
/// Tab title of an automatic layout.
pub(super) const MAIN_TAB: &str = "Main";

/// Most controls in one automatic row.
pub(super) const AUTO_ROW: usize = 6;
/// Automatic layouts up to this many parameters are narrow, and up to the
/// second number medium.
pub(super) const NARROW_UP_TO: usize = 12;
pub(super) const MEDIUM_UP_TO: usize = 40;

/// Envelope picture: share of the width the sustain plateau takes, and the
/// exponent that keeps long times from crowding out short ones.
pub(super) const SUSTAIN_WIDTH: f64 = 0.18;
pub(super) const TIME_EXPONENT: f64 = 0.5;
/// Points per curved envelope segment.
pub(super) const SEGMENT_POINTS: usize = 12;
/// How sharply decay and release curves bend.
pub(super) const SEGMENT_BEND: f64 = 4.0;

/// Bottom of a transfer graph's level axes, in dBFS; the top is 0.
pub const TRANSFER_FLOOR_DB: f64 = -60.0;
/// Frequency span of a response graph, in hertz.
pub const RESPONSE_MIN_HZ: f64 = 20.0;
pub const RESPONSE_MAX_HZ: f64 = 20_000.0;
/// Points a graph helper samples across its width.
pub const GRAPH_POINTS: usize = 96;
