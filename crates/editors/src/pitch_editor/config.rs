//! Pitch editor strings and dimensions.

/// Key context of the editor.
pub(super) const KEY_CONTEXT: &str = "PitchEditor";
/// Panel title.
pub(super) const TITLE: &str = "Plume pitch editor";
/// Element ids.
pub(super) const ROOT_ID: &str = "pitch-editor";
pub(super) const GRID_ID: &str = "pitch-editor-grid";
pub(super) const TOOLBAR_ID: &str = "pitch-editor-tools";
pub(super) const SCALE_ID: &str = "pitch-scale";

/// Shown with no file open.
pub(super) const EMPTY: &str = "No voice open. Right-click an audio clip in the playlist and choose Edit pitch, or use Pitch on a Sampler.";
pub(super) const LOADING: &str = "Finding the notes in";
pub(super) const OPEN_FAILED: &str = "Could not open";
pub(super) const NO_NOTES: &str = "No sung notes found. Plume follows one voice at a time.";
pub(super) const HELP: &str =
    "Drag a note to move it, Alt for free pitch. Drag its ends to stretch, double-click to split.";
pub(super) const RENDERING: &str = "Rendering";
pub(super) const RENDER_FAILED: &str = "Could not render";
pub(super) const SAVE_FAILED: &str = "Could not save the notes";
pub(super) const SAVED_NOT_FITTING: &str =
    "The saved note edits do not fit this recording, so its notes were detected again.";
pub(super) const RENDERED: &str = "The clip now plays";
pub(super) const PLACED: &str = "Placed on the playlist:";
pub(super) const NOT_PLACED: &str = "The playlist has no track for it. Saved as";
pub(super) const NOTHING_TO_LISTEN: &str = "There is nothing to play here.";
pub(super) const MIDI_FAILED: &str = "Could not write the notes";

/// Undo labels in the project.
pub(super) const RENDER_LABEL: &str = "Edit pitch";
pub(super) const NOTES_LABEL: &str = "Pitch to notes";

/// Toolbar buttons: id, label, tooltip.
pub(super) type ToolSpec = (&'static str, &'static str, &'static str);
pub(super) const UNDO: ToolSpec = ("pitch-undo", "Undo", "Undo");
pub(super) const REDO: ToolSpec = ("pitch-redo", "Redo", "Redo");
pub(super) const SPLIT: ToolSpec = ("pitch-split", "Split", "Split the note in half");
pub(super) const JOIN: ToolSpec = ("pitch-join", "Join", "Join with the next note");
pub(super) const RESET: ToolSpec = ("pitch-reset", "Reset", "Back to how it was sung");
pub(super) const LISTEN: ToolSpec = (
    "pitch-listen",
    "Listen",
    "Play the selection, or from the view's start",
);
pub(super) const TO_NOTES: ToolSpec = (
    "pitch-to-notes",
    "To pattern",
    "Write the notes to a new pattern",
);
pub(super) const RENDER: ToolSpec = (
    "pitch-render",
    "Render",
    "Render to a new WAV and play it in the clip",
);
pub(super) const SCALE_TIP: &str = "Scale that notes snap and correct to";
pub(super) const ROOT_MENU: &str = "Root";

/// Knobs: id, label, tooltip name.
pub(super) const ALL_CORRECTION: ToolSpec =
    ("pitch-all-correction", "Tune", "Correction, all notes");
pub(super) const TRANSITION: ToolSpec = ("pitch-transition", "Glide", "Transition time");
pub(super) const CORRECTION: ToolSpec = ("pitch-correction", "Centre", "Correction of the note");
pub(super) const DRIFT: ToolSpec = ("pitch-drift", "Drift", "Slow pitch movement kept");
pub(super) const VIBRATO: ToolSpec = ("pitch-vibrato", "Vibrato", "Vibrato kept");
pub(super) const FORMANT: ToolSpec = ("pitch-formant", "Formant", "Formant shift");
pub(super) const GAIN: ToolSpec = ("pitch-gain", "Gain", "Gain");
/// Range of the gain knob in dB, centred on 0.
pub(super) const GAIN_KNOB_DB: f32 = studio_media::pitch::GAIN_DB_MAX;
pub(super) const PERCENT: f32 = 100.0;

/// Most undo steps kept.
pub(super) const UNDO_MAX: usize = 200;
/// Semitones of an octave move.
pub(super) const OCTAVE: f32 = 12.0;
/// A pitch this close below a scale key counts as on it, in semitones.
pub(super) const ON_KEY: f32 = 0.05;

/// Width of the keyboard at the left.
pub(super) const KEYS_WIDTH: f32 = 44.0;
/// Height of the time ruler.
pub(super) const RULER_HEIGHT: f32 = 16.0;
/// Height of one key row, and its limits.
pub(super) const ROW_HEIGHT: f32 = 16.0;
pub(super) const ROW_HEIGHT_MIN: f32 = 6.0;
pub(super) const ROW_HEIGHT_MAX: f32 = 48.0;
/// Key rows shown before the grid has a size.
pub(super) const ROWS_SHOWN: f32 = 24.0;
/// Middle of the view when no note was found.
pub(super) const MIDDLE_KEY: f32 = 60.0;
/// Smallest grid height.
pub(super) const GRID_MIN_HEIGHT: f32 = 160.0;
/// Shortest view, in seconds.
pub(super) const VIEW_SECONDS_MIN: f64 = 0.05;
/// Pixels from a note's end that grab the end.
pub(super) const EDGE_PIXELS: f32 = 6.0;
/// Largest share of a note's width one end takes.
pub(super) const EDGE_SHARE: f32 = 0.3;
/// Rows above and below a note's pitch that still grab it.
pub(super) const GRAB_ROWS: f32 = 0.6;
/// Pixels the pointer moves before a press becomes a drag.
pub(super) const DRAG_THRESHOLD: f32 = 3.0;
/// Zoom of one wheel line.
pub(super) const ZOOM_STEP: f64 = 1.15;
/// Pixel delta of one wheel line.
pub(super) const WHEEL_LINE_PIXELS: f32 = 16.0;

/// Distance between points of a feather, in pixels.
pub(super) const POINT_PIXELS: f32 = 2.0;
/// Half height of the loudest feather, in rows, and of the quietest.
pub(super) const FEATHER_ROWS: f32 = 0.62;
pub(super) const FEATHER_ROWS_MIN: f32 = 0.1;
/// Length over which a feather narrows to its tips, in pixels.
pub(super) const TAPER_PIXELS: f32 = 7.0;
pub(super) const QUILL_WIDTH: f32 = 1.5;
pub(super) const SUNG_WIDTH: f32 = 1.0;
pub(super) const TARGET_RADIUS: f32 = 3.0;
pub(super) const TARGET_ALPHA: f32 = 0.16;
pub(super) const FEATHER_ALPHA: f32 = 0.7;
pub(super) const SUNG_ALPHA: f32 = 0.6;
pub(super) const OUT_OF_SCALE_ALPHA: f32 = 0.32;
pub(super) const ROOT_ALPHA: f32 = 0.10;
pub(super) const LABEL_SIZE: f32 = 10.0;
pub(super) const LABEL_INSET: f32 = 4.0;
/// Rows at least this high name every key.
pub(super) const NAME_ROW_HEIGHT: f32 = 14.0;
/// Notes at least this wide show their pitch.
pub(super) const NAME_NOTE_WIDTH: f32 = 34.0;
pub(super) const GAP: f32 = 4.0;
pub(super) const GROUP_GAP: f32 = 10.0;
pub(super) const PADDING: f32 = 6.0;

/// Key bindings.
pub(super) const UNDO_KEY: &str = studio_ui::primary_shortcut!("z");
pub(super) const REDO_KEY: &str = studio_ui::primary_shortcut!("shift-z");
pub(super) const SELECT_ALL_KEY: &str = studio_ui::primary_shortcut!("a");
pub(super) const UP_KEY: &str = "up";
pub(super) const DOWN_KEY: &str = "down";
pub(super) const OCTAVE_UP_KEY: &str = "shift-up";
pub(super) const OCTAVE_DOWN_KEY: &str = "shift-down";
