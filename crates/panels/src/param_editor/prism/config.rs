//! Prism editor sizes, colours, labels and the parameter names it reads.

use gpui::Hsla;
use studio_ui::ThemeColors;

/// Width of the editor dialog, wider than any generic layout.
pub(crate) const DIALOG_WIDTH: f32 = 1_300.0;
/// Height every page keeps, so switching pages does not move the dialog.
pub(super) const PAGE_HEIGHT: f32 = 600.0;

/// The theme colours the editor's parts are painted with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Palette {
    pub backdrop: Hsla,
    pub panel: Hsla,
    pub strip: Hsla,
    pub border: Hsla,
    pub display: Hsla,
    pub grid: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub button: Hsla,
}

impl Palette {
    pub(super) fn of(theme: ThemeColors) -> Self {
        Self {
            backdrop: theme.background,
            panel: theme.panel_header,
            strip: theme.panel,
            border: theme.border,
            display: theme.background,
            grid: theme.grid_beat,
            text: theme.text,
            muted: theme.text_muted,
            accent: theme.accent,
            accent_ink: theme.accent_ink,
            button: theme.step_off,
        }
    }
}

/// Opacity of a strip whose switch is off, or whose parameters are missing.
pub(super) const OFF_OPACITY: f32 = 0.45;
pub(super) const MISSING_OPACITY: f32 = 0.3;
/// Opacity of the fill under a curve.
pub(super) const FILL_ALPHA: f32 = 0.18;
/// Back frames of a wavetable display, and how faint the farthest is.
pub(super) const BACK_FRAMES: usize = 7;
pub(super) const BACK_FRAME_ALPHA: f32 = 0.22;
/// Each back frame moves right and up by this share of the display.
pub(super) const FRAME_SHIFT_X: f32 = 0.035;
pub(super) const FRAME_SHIFT_Y: f32 = 0.06;
/// Samples drawn per wavetable cycle and points per curve.
pub(super) const CYCLE_POINTS: usize = 128;
pub(super) const CURVE_POINTS: usize = 96;
pub(super) const GRID_LINES: usize = 3;

pub(super) const GAP: f32 = 6.0;
pub(super) const CELL_GAP: f32 = 4.0;
pub(super) const PADDING: f32 = 6.0;
pub(super) const CORNER: f32 = 4.0;
/// Width of one knob or LCD with its name and value.
pub(super) const CELL_WIDTH: f32 = 46.0;
pub(super) const LINE: f32 = 13.0;
/// Height of the space a missing knob keeps.
pub(super) const KNOB_SPACE: f32 = 22.0;
pub(super) const BUTTON_HEIGHT: f32 = 18.0;
pub(super) const SEGMENT_WIDTH: f32 = 26.0;
pub(super) const BUTTON_PADDING: f32 = 4.0;
pub(super) const PAGE_TAB_WIDTH: f32 = 68.0;
pub(super) const SOURCE_TAB_WIDTH: f32 = 40.0;
pub(super) const ROUTE_WIDTH: f32 = 20.0;
pub(super) const TAB_HEIGHT: f32 = 22.0;

/// Header strip.
pub(super) const HEADER_HEIGHT: f32 = 40.0;
pub(super) const WORDMARK: &str = "PRISM";
pub(super) const PRESET_WIDTH: f32 = 220.0;

/// OSC page sizes.
pub(super) const OSC_COLUMN_WIDTH: f32 = 868.0;
pub(super) const OSC_INFO_WIDTH: f32 = 150.0;
pub(super) const TABLE_WIDTH: f32 = 146.0;
pub(super) const WARP_MODE_WIDTH: f32 = 70.0;
pub(super) const TABLE_DISPLAY: [f32; 2] = [164.0, 64.0];
pub(super) const FILTER_TYPE_WIDTH: f32 = 104.0;
pub(super) const FILTER_DISPLAY: [f32; 2] = [218.0, 56.0];
pub(super) const MACRO_COLUMNS: usize = 4;
pub(super) const SOURCE_DISPLAY: [f32; 2] = [250.0, 96.0];
pub(super) const VOICING_WIDTH: f32 = 214.0;
pub(super) const MOD_CHOICE_WIDTH: f32 = 90.0;
pub(super) const DIVISION_WIDTH: f32 = 60.0;

/// Other pages.
pub(super) const FX_WIDTH: f32 = 244.0;
pub(super) const MATRIX_ROW_HEIGHT: f32 = 30.0;
pub(super) const MATRIX_CHOICE_WIDTH: f32 = 150.0;
pub(super) const MATRIX_SMALL_WIDTH: f32 = 96.0;
pub(super) const MATRIX_INDEX_WIDTH: f32 = 28.0;
pub(super) const MIX_STRIP_WIDTH: f32 = 112.0;

/// Element ids.
pub(super) const PAGE_TAB_ID: &str = "prism-page";
pub(super) const SOURCE_TAB_ID: &str = "prism-source";
pub(super) const SEGMENT_ID: &str = "prism-segment";
pub(super) const ROUTE_ID: &str = "prism-route";
pub(super) const PREVIOUS_ID: &str = "prism-preset-previous";
pub(super) const NEXT_ID: &str = "prism-preset-next";
pub(super) const PAGE_ID: &str = "prism-page-body";
pub(super) const SOURCE_BODY_ID: &str = "prism-source-body";
/// Values under knobs, followed by the knob's label.
pub(super) const VALUE_ID: &str = "prism-value";
pub(super) const UNISON_ROW_ID: &str = "prism-unison";
/// Segment ids are the parameter id times this, plus the choice.
pub(super) const SEGMENT_STRIDE: usize = 64;
pub(super) const PREVIOUS: &str = "<";
pub(super) const NEXT: &str = ">";

/// Page tabs, in order.
pub(super) const PAGE_TITLES: [&str; 5] = ["OSC", "MIX", "FX", "MATRIX", "GLOBAL"];

/// Name prefixes of the oscillators.
pub(super) const OSCILLATORS: [&str; 3] = ["A", "B", "C"];
/// One filter's names.
pub(super) struct FilterNames {
    /// Prefix of its parameter names.
    pub prefix: &'static str,
    pub title: &'static str,
    /// The route label of a source that feeds only this filter.
    pub route: &'static str,
}

pub(super) const FILTERS: [FilterNames; 2] = [
    FilterNames {
        prefix: "F1",
        title: "FILTER 1",
        route: "Filter 1",
    },
    FilterNames {
        prefix: "F2",
        title: "FILTER 2",
        route: "Filter 2",
    },
];
/// A route label that feeds every filter.
pub(super) const ROUTE_BOTH: &str = "Both";
/// Sources a filter's route buttons switch, with their button letters.
pub(super) const ROUTE_SOURCES: [(&str, &str); 5] = [
    ("A", "A"),
    ("B", "B"),
    ("C", "C"),
    ("Noise", "N"),
    ("Sub", "S"),
];
/// Envelope name prefixes, the first being the amplitude envelope.
pub(super) const ENVELOPES: [&str; 4] = ["Amp", "Env 2", "Env 3", "Env 4"];
pub(super) const LFOS: usize = 8;
pub(super) const MACROS: usize = 8;
pub(super) const MOD_ROWS: usize = 16;

/// Oscillator fields.
pub(super) const ON: &str = "On";
pub(super) const TABLE: &str = "Table";
pub(super) const POSITION: &str = "Position";
pub(super) const WARP_MODE: &str = "Warp Mode";
pub(super) const WARP: &str = "Warp";
pub(super) const OCTAVE: &str = "Octave";
pub(super) const SEMI: &str = "Semi";
pub(super) const FINE: &str = "Fine (cents)";
pub(super) const LEVEL: &str = "Level";
pub(super) const PAN: &str = "Pan";
pub(super) const UNISON: &str = "Unison";
pub(super) const DETUNE: &str = "Detune";
pub(super) const BLEND: &str = "Blend";
pub(super) const PHASE: &str = "Phase";
pub(super) const RANDOM_PHASE: &str = "Random Phase";
pub(super) const SPREAD: &str = "Spread";
pub(super) const DETUNE_CURVE: &str = "Detune Curve";
pub(super) const DETUNE_RANGE: &str = "Detune Range (cents)";
pub(super) const ROUTE: &str = "Route";

/// Sub and noise fields.
pub(super) const SUB: &str = "Sub";
pub(super) const NOISE: &str = "Noise";
pub(super) const SHAPE: &str = "Shape";
pub(super) const COLOR: &str = "Color";
pub(super) const PITCH: &str = "Pitch";
pub(super) const KEY_TRACK: &str = "Key Track";
pub(super) const SUB_SHAPES: [&str; 4] = ["SIN", "TRI", "SAW", "SQR"];

/// Filter fields.
pub(super) const TYPE: &str = "Type";
pub(super) const CUTOFF: &str = "Cutoff";
pub(super) const RESONANCE: &str = "Resonance";
pub(super) const DRIVE: &str = "Drive";
pub(super) const FAT: &str = "Fat";
pub(super) const MIX: &str = "Mix";
pub(super) const FILTER_ROUTING: &str = "Filter Routing";

/// Envelope fields and their knob labels.
pub(super) const ENVELOPE_STAGES: [(&str, &str); 5] = [
    ("Attack", "Attack"),
    ("Hold", "Hold"),
    ("Decay", "Decay"),
    ("Sustain", "Sustain"),
    ("Release", "Release"),
];
pub(super) const ENVELOPE_CURVES: [(&str, &str); 3] = [
    ("Attack Curve", "A Curve"),
    ("Decay Curve", "D Curve"),
    ("Release Curve", "R Curve"),
];

/// LFO fields.
pub(super) const LFO_MODE: &str = "Mode";
pub(super) const LFO_RATE: &str = "Rate";
pub(super) const LFO_SYNC: &str = "Sync";
pub(super) const LFO_DIVISION: &str = "Division";
pub(super) const LFO_RETRIGGER: &str = "Retrigger";
pub(super) const LFO_KNOBS: [(&str, &str); 4] = [
    ("Rise", "Rise"),
    ("Delay", "Delay"),
    ("Smooth", "Smooth"),
    ("Phase", "Phase"),
];

/// Modulation row fields and the matrix header.
pub(super) const MOD_SOURCE: &str = "Source";
pub(super) const MOD_AUX: &str = "Aux Source";
pub(super) const MOD_AMOUNT: &str = "Amount";
pub(super) const MOD_DESTINATION: &str = "Destination";
pub(super) const MOD_CURVE: &str = "Curve";
pub(super) const MOD_BIPOLAR: &str = "Bipolar";
pub(super) const MATRIX_HEADER: [&str; 7] = [
    "#",
    "Source",
    "Aux",
    "Amount",
    "Destination",
    "Curve",
    "Bipolar",
];

/// Voicing and global parameters.
pub(super) const VOICE_MODE: &str = "Voice Mode";
pub(super) const LEGATO: &str = "Legato";
pub(super) const POLYPHONY: &str = "Polyphony";
pub(super) const GLIDE: &str = "Glide";
pub(super) const GLIDE_CURVE: &str = "Glide Curve";
pub(super) const ALWAYS_GLIDE: &str = "Always Glide";
pub(super) const VELOCITY: &str = "Velocity Sensitivity";
pub(super) const MASTER_TUNE: &str = "Master Tune (cents)";
pub(super) const MASTER_LEVEL: &str = "Level";
pub(super) const PITCH_ENV: [(&str, &str); 3] = [
    ("Pitch Env Amount", "Amount"),
    ("Pitch Env Decay", "Decay"),
    ("Pitch Env Curve", "Curve"),
];

/// Effects, in rack order, with their fields after the "On" switch.
pub(super) const EFFECTS: [(&str, &[&str]); 10] = [
    ("Hyper", &["Rate", "Detune", "Unison", "Mix"]),
    ("Distortion", &["Mode", "Shape", "Drive", "Mix"]),
    ("Flanger", &["Rate", "Depth", "Feedback", "Mix"]),
    ("Phaser", &["Rate", "Depth", "Feedback", "Mix"]),
    ("Chorus", &["Rate", "Depth", "Mix"]),
    ("Delay", &["Sync", "Time", "Feedback", "Mix", "Ping-pong"]),
    (
        "Compressor",
        &["Threshold", "Ratio", "Attack", "Release", "Gain"],
    ),
    ("Reverb", &["Size", "Decay", "Damping", "Mix"]),
    ("EQ", &["Low Freq", "Low Gain", "High Freq", "High Gain"]),
    ("FX Filter", &["Type", "Cutoff", "Resonance", "Mix"]),
];

/// Section titles.
pub(super) const SUB_TITLE: &str = "SUB";
pub(super) const NOISE_TITLE: &str = "NOISE";
pub(super) const OSC_TITLE: &str = "OSC";
pub(super) const MACROS_TITLE: &str = "MACROS";
pub(super) const VOICING_TITLE: &str = "VOICING";
pub(super) const ROUTING_TITLE: &str = "FILTER ROUTING";
pub(super) const UNISON_TITLE: &str = "UNISON";
pub(super) const MASTER_TITLE: &str = "MASTER";
pub(super) const TUNING_TITLE: &str = "TUNING";
pub(super) const PITCH_ENV_TITLE: &str = "PITCH ENVELOPE";
pub(super) const FILES_TITLE: &str = "WAVETABLE FILES";
pub(super) const VELOCITY_TITLE: &str = "VELOCITY";
pub(super) const NOTE_TITLE: &str = "NOTE";
pub(super) const VELO_TAB: &str = "VELO";
pub(super) const NOTE_TAB: &str = "NOTE";
pub(super) const ENV_TAB: &str = "ENV";
pub(super) const LFO_TAB: &str = "LFO";
pub(super) const MACRO: &str = "Macro";

/// Short knob labels.
pub(super) const LABEL_LEVEL: &str = "Level";
pub(super) const LABEL_PAN: &str = "Pan";
pub(super) const LABEL_UNISON: &str = "Unison";
pub(super) const LABEL_DETUNE: &str = "Detune";
pub(super) const LABEL_BLEND: &str = "Blend";
pub(super) const LABEL_PHASE: &str = "Phase";
pub(super) const LABEL_RANDOM: &str = "Rand";
pub(super) const LABEL_POSITION: &str = "Wt Pos";
pub(super) const LABEL_WARP: &str = "Warp";
pub(super) const LABEL_OCTAVE: &str = "Oct";
pub(super) const LABEL_SEMI: &str = "Semi";
pub(super) const LABEL_FINE: &str = "Fine";
pub(super) const LABEL_CUTOFF: &str = "Cutoff";
pub(super) const LABEL_RESONANCE: &str = "Res";
pub(super) const LABEL_DRIVE: &str = "Drive";
pub(super) const LABEL_FAT: &str = "Fat";
pub(super) const LABEL_MIX: &str = "Mix";
pub(super) const LABEL_COLOR: &str = "Color";
pub(super) const LABEL_PITCH: &str = "Pitch";
pub(super) const LABEL_KEY: &str = "Key Trk";
pub(super) const LABEL_RATE: &str = "Rate";
pub(super) const LABEL_SYNC: &str = "Sync";
pub(super) const LABEL_RETRIGGER: &str = "Retrig";
pub(super) const LABEL_POLY: &str = "Poly";
pub(super) const LABEL_PORTA: &str = "Porta";
pub(super) const LABEL_CURVE: &str = "Curve";
pub(super) const LABEL_ALWAYS: &str = "Always";
pub(super) const LABEL_LEGATO: &str = "Legato";
pub(super) const LABEL_SPREAD: &str = "Spread";
pub(super) const LABEL_RANGE: &str = "Range";
pub(super) const LABEL_ROUTE: &str = "Route";
pub(super) const LABEL_TUNE: &str = "Tune";
pub(super) const LABEL_VELOCITY: &str = "Velocity";
pub(super) const LABEL_VOICES: &str = "Voices";
pub(super) const LABEL_MASTER: &str = "Master";

/// `prefix field`, the name of one parameter of a block.
pub(super) fn field(prefix: &str, field: &str) -> String {
    format!("{prefix} {field}")
}

/// Name prefix of LFO `index` (from 0).
pub(super) fn lfo_prefix(index: usize) -> String {
    format!("LFO {}", index + 1)
}

/// Name prefix of modulation row `index` (from 0).
pub(super) fn mod_prefix(index: usize) -> String {
    format!("Mod {}", index + 1)
}

/// Name of macro `index` (from 0).
pub(super) fn macro_name(index: usize) -> String {
    format!("{MACRO} {}", index + 1)
}

/// Tab label of a numbered source.
pub(super) fn source_label(kind: &str, index: usize) -> String {
    format!("{kind} {}", index + 1)
}
