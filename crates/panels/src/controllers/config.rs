//! Controller editor labels, presets and dimensions.

use studio_core::{AutomationPoint, CurveShape, LfoShape, PPQ, Tick};

/// Dialog width in pixels.
pub(super) const EDITOR_WIDTH: f32 = 460.0;
/// Gap between rows and controls.
pub(super) const GAP: f32 = 8.0;
/// Gap between a control and its caption.
pub(super) const CAPTION_GAP: f32 = 2.0;
/// Side of the X-Y pad and height of the envelope view.
pub(super) const PAD_SIZE: f32 = 120.0;
/// Diameter of the X-Y pad's position dot.
pub(super) const DOT_SIZE: f32 = 8.0;
/// Width of the envelope view.
pub(super) const ENVELOPE_WIDTH: f32 = 300.0;
/// Characters shown by the small LCDs.
pub(super) const LCD_CHARS: usize = 4;

pub(super) const MENU_CREATE_PEAK: &str = "Create peak controller";
pub(super) const MENU_CREATE_FORMULA: &str = "Create formula controller";
pub(super) const MENU_CREATE_XY: &str = "Create X-Y controller";
pub(super) const MENU_CREATE_ENVELOPE: &str = "Create envelope controller";
pub(super) const MENU_CREATE_KEYBOARD: &str = "Create keyboard controller";
pub(super) const MENU_EDIT_CONTROLLERS: &str = "Edit controller";
pub(super) const MENU_NO_CONTROLLERS: &str = "No controllers";

pub(super) const KIND_PEAK: &str = "Peak";
pub(super) const KIND_ENVELOPE: &str = "Envelope";
pub(super) const KIND_KEYBOARD: &str = "Keyboard";
pub(super) const KIND_FORMULA: &str = "Formula";
pub(super) const KIND_XY: &str = "X-Y";

pub(super) const BASE: &str = "Base";
pub(super) const VOLUME: &str = "Volume";
pub(super) const TENSION: &str = "Tension";
pub(super) const ATTACK: &str = "Attack";
pub(super) const RELEASE: &str = "Release";
pub(super) const SOURCE: &str = "Source";
pub(super) const SOURCE_HINT: &str = "Mixer track whose level is followed. Drag to change.";
pub(super) const CHANNEL: &str = "Channel";
pub(super) const CHANNEL_HINT: &str = "Channel whose notes it follows. Drag to change.";
pub(super) const NO_CHANNEL: &str = "None";
pub(super) const SUSTAIN: &str = "Sustain";
pub(super) const SUSTAIN_HINT: &str = "Point held while the note is held. Drag to change.";
pub(super) const SUSTAIN_OFF: &str = "Off";
pub(super) const SHAPES: &str = "Shape";
pub(super) const KEY_LOW: &str = "Low key";
pub(super) const KEY_HIGH: &str = "High key";
pub(super) const KEY_HINT: &str = "Key range mapped onto the pitch output. Drag to change.";
pub(super) const EXPRESSION_HINT: &str = "Inputs a, b, c, time, beat. Functions sin cos tan abs sqrt exp log floor ceil frac min max pow clamp. Enter to apply.";
pub(super) const KNOB_A: &str = "A";
pub(super) const KNOB_B: &str = "B";
pub(super) const KNOB_C: &str = "C";
pub(super) const AXIS_X: &str = "X";
pub(super) const AXIS_Y: &str = "Y";
pub(super) const LFO: &str = "LFO";
pub(super) const LFO_AMOUNT: &str = "Amount";
pub(super) const LFO_SPEED: &str = "Speed";
pub(super) const LFO_SYNC: &str = "Sync";
pub(super) const LFO_SYNC_HINT: &str = "Cycle length in beats, or free running. Drag to change.";
pub(super) const LFO_FREE: &str = "Free";
pub(super) const TARGETS: &str = "Targets";
pub(super) const NO_TARGETS: &str = "Nothing linked yet.";
pub(super) const ADD_TARGET: &str = "Link target";
pub(super) const UNLINK: &str = "Unlink";
pub(super) const LINK_MIN: &str = "Min";
pub(super) const LINK_MAX: &str = "Max";
pub(super) const OUTPUT_PREFIX: &str = "Out";
pub(super) const TEMPO_TARGET: &str = "Tempo";
pub(super) const MASTER: &str = "Master";
pub(super) const INSERT: &str = "Insert";
pub(super) const VOLUME_SUFFIX: &str = "volume";
pub(super) const PAN_SUFFIX: &str = "pan";
pub(super) const PITCH_SUFFIX: &str = "pitch";
pub(super) const PARAM_TARGET: &str = "Parameter";

pub(super) const EDIT_CONTROLLER: &str = "Change controller";
pub(super) const ADD_CONTROLLER: &str = "Add controller";

/// LFO shapes in the order the shape button cycles through them.
pub(super) const LFO_SHAPES: [(LfoShape, &str); 4] = [
    (LfoShape::Sine, "Sine"),
    (LfoShape::Triangle, "Triangle"),
    (LfoShape::Saw, "Saw"),
    (LfoShape::Square, "Square"),
];

/// Synced LFO cycle lengths in beats; `None` runs free.
pub(super) const LFO_SYNC_STEPS: [Option<f32>; 9] = [
    None,
    Some(0.25),
    Some(0.5),
    Some(1.0),
    Some(2.0),
    Some(4.0),
    Some(8.0),
    Some(16.0),
    Some(32.0),
];

/// Formula presets offered beside the expression field.
pub(super) const FORMULA_PRESETS: [(&str, &str); 4] = [
    ("Beat sine", "0.5 + 0.5 * sin(beat * 2 * pi)"),
    ("Bar ramp", "frac(beat / 4)"),
    ("Mix a b", "a * (1 - c) + b * c"),
    ("Steps", "floor(frac(beat) * 4) / 3"),
];

fn point(time: u32, value: f32) -> AutomationPoint {
    AutomationPoint {
        time: Tick(u64::from(time)),
        value,
        shape: CurveShape::Single,
        tension: 0.0,
    }
}

/// Envelope shapes: name, points and sustain point.
pub(super) fn envelope_presets() -> [(&'static str, Vec<AutomationPoint>, Option<u16>); 4] {
    [
        (
            "ADSR",
            vec![
                point(0, 0.0),
                point(PPQ / 8, 1.0),
                point(PPQ / 2, 0.6),
                point(PPQ, 0.0),
            ],
            Some(2),
        ),
        ("Decay", vec![point(0, 1.0), point(PPQ, 0.0)], None),
        ("Swell", vec![point(0, 0.0), point(PPQ * 2, 1.0)], Some(1)),
        ("Duck", vec![point(0, 0.0), point(PPQ / 2, 1.0)], None),
    ]
}

/// LFO speed range shown by its knob, in cycles per second, on a log scale.
pub(super) const LFO_KNOB_HZ: (f32, f32) = (0.05, 20.0);
/// Peak follower times shown by their knobs, in milliseconds.
pub(super) const PEAK_KNOB_MS: f32 = 1_000.0;
