//! Audio editor strings and dimensions.

use studio_core::FadeCurve;

/// What the Normalize menu scales to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Target {
    /// A peak in dBFS.
    Peak(f32),
    /// An integrated loudness in LUFS.
    Loudness(f32),
}

/// Key context of the editor.
pub(super) const KEY_CONTEXT: &str = "AudioEditor";
/// Panel title.
pub const AUDIO_EDITOR_TITLE: &str = "Audio editor";
/// Element ids.
pub(super) const WAVE_ID: &str = "audio-editor-wave";
pub(super) const TOOLBAR_ID: &str = "audio-editor-tools";

/// Shown with no file open.
pub(super) const EMPTY: &str = "No audio open. Right-click an audio clip in the playlist and choose Edit audio, or use Edit on a Sampler.";
pub(super) const LOADING: &str = "Loading";
pub(super) const NEED_SELECTION: &str = "Select a range first.";
pub(super) const SAVED: &str = "Saved";
pub(super) const SENT: &str = "Sent to the playlist:";
pub(super) const UPDATED_CLIP: &str = "and the clip plays it";
pub(super) const UPDATED_CHANNEL: &str = "and the channel plays it";
pub(super) const REPLACED: &str = "Replaced the original";
pub(super) const INSERTED: &str = "Inserted the recording";
pub(super) const TAKE_KEPT: &str = "Busy with another edit. The recording is in";
pub(super) const RECORDING: &str = "Recording the audio input";
pub(super) const RECORD_FAILED: &str = "Could not record";
pub(super) const NOTHING_RECORDED: &str = "Nothing was recorded.";
/// Status while an edit runs, before its name.
pub(super) const WORKING: &str = "Working:";
pub(super) const NO_TRACK: &str = "The playlist has no track to place the audio on.";
pub(super) const SAVE_FAILED: &str = "Could not save";
pub(super) const OPEN_FAILED: &str = "Could not open";
/// Name Save as suggests for a recording that was never a file.
pub(super) const UNTITLED: &str = "Recording";
/// Undo label of Send to playlist.
pub(super) const SEND_LABEL: &str = "Send audio to playlist";
/// Undo label of Save to project.
pub(super) const REPLACE_LABEL: &str = "Replace sample";

/// Toolbar buttons: id, label, tooltip.
pub(super) type ToolSpec = (&'static str, &'static str, &'static str);
pub(super) const UNDO: ToolSpec = ("ae-undo", "Undo", "Undo");
pub(super) const REDO: ToolSpec = ("ae-redo", "Redo", "Redo");
pub(super) const CUT: ToolSpec = ("ae-cut", "Cut", "Cut");
pub(super) const COPY: ToolSpec = ("ae-copy", "Copy", "Copy");
pub(super) const PASTE: ToolSpec = ("ae-paste", "Paste", "Paste");
pub(super) const DELETE: ToolSpec = ("ae-delete", "Delete", "Delete");
pub(super) const TRIM: ToolSpec = ("ae-trim", "Trim", "Trim");
pub(super) const SILENCE: ToolSpec = ("ae-silence", "Silence", "Silence");
pub(super) const NORMALIZE: ToolSpec = ("ae-normalize", "Normalize", "Normalize to a level");
pub(super) const REMOVE_DC: ToolSpec = ("ae-remove-dc", "Remove DC", "Remove constant offset");
pub(super) const LOOP: ToolSpec = ("ae-loop", "Loop", "Crossfade the loop end");
pub(super) const LEARN_NOISE: ToolSpec = (
    "ae-learn-noise",
    "Learn noise",
    "Learn noise from the selection",
);
pub(super) const REDUCE_NOISE: ToolSpec = (
    "ae-reduce-noise",
    "Reduce noise",
    "Reduce the learned noise",
);
pub(super) const CURVE: ToolSpec = ("ae-curve", "Curve", "Shape of the fades");
pub(super) const REVERSE: ToolSpec = ("ae-reverse", "Reverse", "Reverse");
pub(super) const FADE_IN: ToolSpec = ("ae-fade-in", "Fade in", "Fade in");
pub(super) const FADE_OUT: ToolSpec = ("ae-fade-out", "Fade out", "Fade out");
pub(super) const GAIN_UP: ToolSpec = ("ae-gain-up", "+3 dB", "+3 dB");
pub(super) const GAIN_DOWN: ToolSpec = ("ae-gain-down", "-3 dB", "-3 dB");
pub(super) const INSERT_SILENCE: ToolSpec =
    ("ae-insert-silence", "Insert silence", "Insert silence");
/// Status text only: the separation has no button, since it is too slow for
/// the main thread on a long file.
pub(super) const ISOLATE: &str = "Isolate";
pub(super) const ZOOM_IN: ToolSpec = ("ae-zoom-in", "Zoom +", "Zoom in");
pub(super) const ZOOM_OUT: ToolSpec = ("ae-zoom-out", "Zoom -", "Zoom out");
pub(super) const ZOOM_FIT: ToolSpec = ("ae-zoom-fit", "Fit", "Fit waveform");
pub(super) const ZOOM_SELECTION: ToolSpec = ("ae-zoom-selection", "Zoom sel", "Zoom to selection");
pub(super) const SNAP: ToolSpec = ("ae-snap", "Zero snap", "Snap selections to zero crossings");
pub(super) const RECORD: ToolSpec = ("ae-record", "Record", "Record the audio input");
pub(super) const STOP: ToolSpec = ("ae-record", "Stop", "Stop recording");
pub(super) const SAVE_TO_PROJECT: ToolSpec = (
    "ae-save-project",
    "Save to project",
    "Save a copy and use it",
);
pub(super) const SAVE_AS: ToolSpec = ("ae-save-as", "Save as", "Save as WAV");
pub(super) const SEND: ToolSpec = ("ae-send", "Send to playlist", "Send to playlist");

/// Normalize menu: label and target.
pub(super) const NORMALIZE_TARGETS: [(&str, Target); 8] = [
    ("Peak 0 dB", Target::Peak(0.0)),
    ("Peak -0.3 dB", Target::Peak(-0.3)),
    ("Peak -1 dB", Target::Peak(-1.0)),
    ("Peak -3 dB", Target::Peak(-3.0)),
    ("Loudness -9 LUFS", Target::Loudness(-9.0)),
    ("Loudness -14 LUFS", Target::Loudness(-14.0)),
    ("Loudness -16 LUFS", Target::Loudness(-16.0)),
    ("Loudness -23 LUFS", Target::Loudness(-23.0)),
];
/// Fade curve menu.
pub(super) const CURVES: [(&str, FadeCurve); 5] = [
    ("Linear", FadeCurve::Linear),
    ("Equal power", FadeCurve::EqualPower),
    ("Exponential", FadeCurve::Exponential),
    ("Logarithmic", FadeCurve::Logarithmic),
    ("S-curve", FadeCurve::SCurve),
];
/// Loop crossfade menu: label and length in seconds.
pub(super) const LOOP_FADES: [(&str, f64); 5] = [
    ("Crossfade 10 ms", 0.01),
    ("Crossfade 25 ms", 0.025),
    ("Crossfade 50 ms", 0.05),
    ("Crossfade 100 ms", 0.1),
    ("Crossfade 250 ms", 0.25),
];
/// Noise reduction knob.
pub(super) const NOISE_KNOB_ID: &str = "ae-noise-amount";
pub(super) const NOISE_KNOB: &str = "Noise reduction amount";
/// Percent per unit.
pub(super) const PERCENT: f32 = 100.0;
/// Gain step of the +3 / -3 dB buttons.
pub(super) const GAIN_STEP_DB: f32 = 3.0;
/// Inserted silence with no selection, in seconds.
pub(super) const INSERT_SECONDS: f64 = 1.0;
/// Each zoom step shows this fraction of the frames shown before.
pub(super) const ZOOM_FACTOR: f64 = 0.5;
/// Fewest frames the view shows.
pub(super) const MIN_VIEW_FRAMES: usize = 16;
/// Views of at most this many frames are drawn from the samples; longer ones
/// from the peaks, whose finest bins hold 64 frames.
pub(super) const FINE_VIEW_FRAMES: usize = 65_536;
/// Scroll wheel pixels that move the view by its own width.
pub(super) const SCROLL_PIXELS_PER_VIEW: f32 = 400.0;
/// Pixel delta of one wheel line.
pub(super) const WHEEL_LINE_PIXELS: f32 = 16.0;
/// Waveform height.
pub(super) const WAVE_HEIGHT: f32 = 260.0;
/// Width of the cursor line.
pub(super) const CURSOR_WIDTH: f32 = 1.0;
/// Gap between toolbar items.
pub(super) const GAP: f32 = 4.0;
/// Panel padding.
pub(super) const PADDING: f32 = 6.0;

/// Key bindings.
pub(super) const UNDO_KEY: &str = studio_ui::primary_shortcut!("z");
pub(super) const REDO_KEY: &str = studio_ui::primary_shortcut!("shift-z");
pub(super) const CUT_KEY: &str = studio_ui::primary_shortcut!("x");
pub(super) const COPY_KEY: &str = studio_ui::primary_shortcut!("c");
pub(super) const PASTE_KEY: &str = studio_ui::primary_shortcut!("v");
pub(super) const DELETE_KEY: &str = "delete";
pub(super) const BACKSPACE_KEY: &str = "backspace";
pub(super) const SELECT_ALL_KEY: &str = studio_ui::primary_shortcut!("a");
