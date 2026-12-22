//! Audio editor strings and dimensions.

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
pub(super) const NO_TRACK: &str = "The playlist has no track to place the audio on.";
pub(super) const SAVE_FAILED: &str = "Could not save";
pub(super) const OPEN_FAILED: &str = "Could not open";
/// Added to the source name for the file Save as suggests and Send to
/// playlist writes.
pub(super) const EDITED_SUFFIX: &str = " edit";
/// Extension of saved files.
pub(super) const WAV_EXTENSION: &str = "wav";
/// Undo label of Send to playlist.
pub(super) const SEND_LABEL: &str = "Send audio to playlist";
/// Most numbered names tried for an unused output file.
pub(super) const MAX_NAME_TRIES: usize = 999;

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
pub(super) const NORMALIZE: ToolSpec = ("ae-normalize", "Normalize", "Normalize");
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
pub(super) const SAVE_AS: ToolSpec = ("ae-save-as", "Save as", "Save as WAV");
pub(super) const SEND: ToolSpec = ("ae-send", "Send to playlist", "Send to playlist");

/// Gain step of the +3 / -3 dB buttons.
pub(super) const GAIN_STEP_DB: f32 = 3.0;
/// Inserted silence with no selection, in seconds.
pub(super) const INSERT_SECONDS: f64 = 1.0;
/// Each zoom step shows this fraction of the frames shown before.
pub(super) const ZOOM_FACTOR: f64 = 0.5;
/// Fewest frames the view shows.
pub(super) const MIN_VIEW_FRAMES: usize = 64;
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
