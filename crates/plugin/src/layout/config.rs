//! Layout constants.

/// Suffixes of the four ADSR parameter names, in order.
pub(super) const ADSR_SUFFIXES: [&str; 4] = ["Attack", "Decay", "Sustain", "Release"];

/// Unit suffixes of parameter names and the short marks their labels show,
/// so a name such as "Unison Detune (cents)" fits two lines under a knob.
pub(super) const LABEL_UNITS: [(&str, &str); 1] = [(" (cents)", " ¢")];

/// Words that keep their capital inside a label.
pub(super) const PROPER_NAMES: [&str; 2] = ["Haas", "Doppler"];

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

/// Points across one wave cycle, filter response or falling envelope.
pub(super) const CURVE_POINTS: usize = 96;
/// Duty cycle of a square.
pub(super) const PULSE_WIDTH: f64 = 0.5;
/// Mixes the step number into a repeatable noise picture.
pub(super) const NOISE_SEED: u64 = 0x9e37_79b9_7f4a_7c15;
/// Filter picture: the frequency axis, the decibel range drawn, the
/// tallest resonant peak, and the Q that resonance 0 and 1 give.
pub(super) const FILTER_MIN_HZ: f64 = 20.0;
pub(super) const FILTER_MAX_HZ: f64 = 20_000.0;
pub(super) const FILTER_FLOOR_DB: f64 = -36.0;
pub(super) const FILTER_CEILING_DB: f64 = 18.0;
pub(super) const FILTER_PEAK_DB: f64 = 18.0;
pub(super) const RESONANCE_Q_MIN: f64 = 0.5;
pub(super) const RESONANCE_Q_RANGE: f64 = 7.5;

/// Keys a root-key strip shows either side of the root.
pub(super) const KEYS_AROUND: u8 = 14;
/// The highest MIDI key.
pub(super) const TOP_KEY: u8 = 127;
/// Falls drawn by `fall_curve` reach e^-this, about 5 %, at their time, so
/// the tail stays visible on a linear axis.
pub(super) const FALL_RATE: f64 = 3.0;

/// Bottom of a transfer graph's level axes, in dBFS; the top is 0.
pub const TRANSFER_FLOOR_DB: f64 = -60.0;
/// Frequency span of a response graph, in hertz.
pub const RESPONSE_MIN_HZ: f64 = 20.0;
pub const RESPONSE_MAX_HZ: f64 = 20_000.0;
/// Points a graph helper samples across its width.
pub const GRAPH_POINTS: usize = 96;

/// An editable curve picks the point nearest a click when it lies within
/// this distance, in shares of the curve's width and height.
pub(super) const PICK_RADIUS: f32 = 0.04;
