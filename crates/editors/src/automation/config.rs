//! Envelope editor labels, sizes, gesture response and tool options.

use studio_core::{CurveShape, LfoShape};

pub(super) const WIDTH: f32 = 720.0;
pub(super) const CANVAS_HEIGHT: f32 = 240.0;
/// Shortest stretch of time shown, in bars.
pub(super) const MIN_BARS: u64 = 4;
/// Room shown after the last point, as a share of its time.
pub(super) const TAIL_SHARE: f64 = 0.25;
/// Clicks this close to a point, in pixels, grab it.
pub(super) const HIT_RADIUS: f32 = 7.0;
/// Size of a drawn point.
pub(super) const POINT_SIZE: f32 = 7.0;
/// Size of a drawn tension handle.
pub(super) const HANDLE_SIZE: f32 = 6.0;
/// Width of the envelope line.
pub(super) const LINE_WIDTH: f32 = 2.0;
/// Horizontal distance between line samples, in pixels.
pub(super) const LINE_STEP: f32 = 1.0;
/// Tension change per pixel of vertical drag.
pub(super) const TENSION_PER_PIXEL: f32 = 0.01;
/// Value scale change per pixel of Alt-drag upward.
pub(super) const SCALE_PER_PIXEL: f32 = 0.01;
/// Opacity of beat lines.
pub(super) const GRID_ALPHA: f32 = 0.5;
/// Opacity of the selection box fill.
pub(super) const SELECT_ALPHA: f32 = 0.15;
/// Width of the paste cursor line.
pub(super) const CURSOR_WIDTH: f32 = 1.0;

pub(super) const CANVAS_ID: &str = "automation-canvas";
/// What a screen reader calls the canvas.
pub(super) const CANVAS_NAME: &str = "Automation points";
pub(super) const SHAPE_ID: &str = "automation-shape";
pub(super) const TOOL_ID: &str = "automation-tool";
pub(super) const LFO_ID: &str = "automation-lfo";
pub(super) const REMOVED: &str = "This automation clip was deleted.";
pub(super) const HELP: &str = "Click to add a point and drag to move the selection. Shift-click \
adds a point to the selection, Shift-drag selects a box, Alt-drag scales the selected values. \
Right-click deletes. Drag a round handle to bend its segment. Cmd or Ctrl inverts snap.";
pub(super) const SHAPE_LABEL: &str = "Segment";
pub(super) const NO_SELECTION: &str = "Select a point to set the shape of the segment after it.";
pub(super) const SNAP_LABEL: &str = "Snap";
pub(super) const COPY_LABEL: &str = "Copy";
pub(super) const PASTE_LABEL: &str = "Paste";
pub(super) const DELETE_LABEL: &str = "Delete";
pub(super) const INIT_LABEL: &str = "Init from current value";
pub(super) const INIT_UNAVAILABLE: &str = "The target has no value to read.";
pub(super) const LFO_LABEL: &str = "LFO";
pub(super) const LFO_APPLY: &str = "Fill";
pub(super) const LFO_APPLY_HINT: &str = "Fills the selection, or the whole clip.";
pub(super) const RATE_LABEL: &str = "rate";
pub(super) const AMPLITUDE_LABEL: &str = "amp";
pub(super) const PHASE_LABEL: &str = "phase";
pub(super) const TENSION_LABEL: &str = "tension";
pub(super) const TARGET_LABEL: &str = "Target";
pub(super) const LINKS_LABEL: &str = "Linked";
pub(super) const NOT_LINKED: &str = "nothing";
pub(super) const LINK_BUTTON: &str = "Link to controller...";
pub(super) const CC_PREFIX: &str = "CC";
pub(super) const NOTE_PREFIX: &str = "Note";
pub(super) const PITCH_BEND: &str = "Pitch bend";
pub(super) const MIDI_CHANNEL_PREFIX: &str = "ch";
pub(super) const LINK_SEPARATOR: &str = ", ";

/// Element ids of the tool buttons.
pub(super) const LINK_TOOL: usize = 0;
pub(super) const SNAP_TOOL: usize = 1;
pub(super) const COPY_TOOL: usize = 2;
pub(super) const PASTE_TOOL: usize = 3;
pub(super) const DELETE_TOOL: usize = 4;
pub(super) const INIT_TOOL: usize = 5;

/// Keys the canvas answers when focused.
pub(super) const DELETE_KEYS: [&str; 2] = ["delete", "backspace"];
pub(super) const COPY_KEY: &str = "c";
pub(super) const PASTE_KEY: &str = "v";
pub(super) const SELECT_ALL_KEY: &str = "a";

/// Shape buttons in display order.
pub(super) const SHAPES: [(CurveShape, &str); 6] = [
    (CurveShape::Single, "Single"),
    (CurveShape::DoubleCurve, "Double"),
    (CurveShape::Hold, "Hold"),
    (CurveShape::Stairs, "Stairs"),
    (CurveShape::Smooth, "Smooth"),
    (CurveShape::Pulse, "Pulse"),
];

/// Settings in the LFO row, before its Fill button.
pub(super) const LFO_SETTINGS: usize = 5;
/// LFO tool waves.
pub(super) const LFO_SHAPES: [(LfoShape, &str); 4] = [
    (LfoShape::Sine, "Sine"),
    (LfoShape::Triangle, "Triangle"),
    (LfoShape::Square, "Square"),
    (LfoShape::Saw, "Saw"),
];
/// LFO tool cycle lengths in beats.
pub(super) const LFO_RATES: [(f64, &str); 6] = [
    (1.0, "1/4"),
    (0.25, "1/16"),
    (0.5, "1/8"),
    (2.0, "1/2"),
    (4.0, "1 bar"),
    (8.0, "2 bars"),
];
/// LFO tool amplitudes, peak to peak.
pub(super) const LFO_AMPLITUDES: [f32; 5] = [0.5, 0.75, 1.0, 0.25, 0.1];
/// LFO tool phases in cycles.
pub(super) const LFO_PHASES: [f64; 4] = [0.0, 0.25, 0.5, 0.75];
/// LFO tool tensions.
pub(super) const LFO_TENSIONS: [f32; 5] = [0.0, 0.5, 1.0, -1.0, -0.5];
