//! Playlist view identities and clip painting metrics.

use studio_state::steps::PatternEditTarget;

use super::ruler::TimeStep;

pub(crate) const KEY_CONTEXT: &str = "Playlist";
pub(crate) const TYPING_CONTEXT: &str = "Playlist TypingPiano";
/// Opens the selected clip's properties.
pub(crate) const CLIP_PROPERTIES_KEY: &str = "f2";

/// Inset of the clip body from the clip edges.
pub(super) const CLIP_INSET: f32 = 4.0;
/// Height of the clip caption strip that holds the name.
pub(crate) const CAPTION_HEIGHT: f32 = 15.0;
/// Gap that separates a clip from the next one.
pub(super) const CLIP_SEAM: f32 = 2.0;
/// Corner radius of a clip.
pub(super) const CLIP_CORNER: f32 = 3.0;
/// Space between the caption and the notes or the waveform.
pub(super) const CLIP_BODY_GAP: f32 = 2.0;
/// Side of the type icon in the caption, which opens the clip menu.
pub(super) const CLIP_ICON_SIZE: f32 = 11.0;
pub(super) const CLIP_ICON_INSET: f32 = 4.0;
/// The pattern clip glyph on its 16 unit grid: left, top, right and bottom of
/// the frame, and of each step inside it.
pub(super) const PATTERN_ICON_GRID: f32 = 16.0;
pub(super) const PATTERN_ICON_FRAME: [f32; 4] = [1.0, 2.5, 15.0, 13.5];
pub(super) const PATTERN_ICON_STEPS: [[f32; 4]; 3] = [
    [3.5, 7.5, 6.5, 8.75],
    [9.5, 7.5, 12.5, 8.75],
    [6.5, 10.0, 9.5, 11.25],
];
/// Height of the frame's title bar, on the same grid.
pub(super) const PATTERN_ICON_BAR: f32 = 3.0;
/// Left part of the caption the type icon takes. The name follows it.
pub(crate) const CLIP_ICON_ZONE: f32 = 16.0;
/// Darkest caption strip, so every project color reads as a tint.
pub(super) const CAPTION_LIGHTNESS: f32 = 0.71;
/// Thinnest miniature note.
pub(super) const MINI_NOTE_MIN_HEIGHT: f32 = 2.0;
/// Largest share of a low band the thinnest note takes, so the notes of a chord
/// stay apart in a picker item.
pub(super) const MINI_NOTE_MIN_SHARE: f32 = 0.125;
/// Thickest miniature note.
pub(super) const MINI_NOTE_MAX_HEIGHT: f32 = 4.0;
/// Shortest miniature note. Narrow enough that eighth notes stay apart at the
/// starting zoom.
pub(super) const MINI_NOTE_MIN_WIDTH: f32 = 2.0;
/// Largest screen gap, in pixels, between miniature notes that merge into one quad.
pub(super) const MINI_MERGE_GAP: f32 = 0.5;
/// Upper bound on miniature notes drawn per clip.
pub(super) const MAX_MINI_NOTES: usize = 2048;
/// Opacity of miniature notes and waveforms.
pub(super) const INK_ALPHA: f32 = 0.92;
/// Opacity of miniature notes and waveforms in a muted clip.
pub(super) const MUTED_INK_ALPHA: f32 = 0.45;
/// Opacity of a muted clip face.
pub(super) const MUTED_ALPHA: f32 = 0.52;
/// Opacity of a clip body under its caption.
pub(super) const OVERVIEW_ALPHA: f32 = 0.55;
/// Width of the envelope line in an automation clip.
pub(super) const ENVELOPE_WIDTH: f32 = 1.5;
/// Horizontal distance between envelope samples, in pixels.
pub(super) const ENVELOPE_STEP: f32 = 2.0;

/// Narrowest gap, in pixels, between song time marks on the ruler.
pub(super) const MIN_TIME_MARK_PX: f64 = 56.0;
pub(super) const SECONDS_PER_MINUTE: u64 = 60;
/// Song time ruler steps, finest first.
pub(super) const TIME_STEPS: [TimeStep; 15] = [
    TimeStep {
        seconds: 0.1,
        decimals: 1,
    },
    TimeStep {
        seconds: 0.25,
        decimals: 2,
    },
    TimeStep {
        seconds: 0.5,
        decimals: 1,
    },
    TimeStep {
        seconds: 1.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 2.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 5.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 10.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 15.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 30.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 60.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 120.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 300.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 600.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 1800.0,
        decimals: 0,
    },
    TimeStep {
        seconds: 3600.0,
        decimals: 0,
    },
];
pub(crate) const RULER_BUTTON_ID: &str = "playlist-ruler-time";
pub(crate) const RULER_TIME_LABEL: &str = "Time";
pub(crate) const RULER_TOOLTIP: &str = "Ruler time format";
/// Clips whose drawing data one editor keeps before starting over.
pub(super) const MAX_CACHED_CLIPS: usize = 4096;
/// Widest envelope, in samples, cached whole. Wider clips sample what is visible.
pub(super) const MAX_ENVELOPE_SAMPLES: usize = 8192;
/// Widest waveform, in pixel columns, cached whole.
pub(super) const MAX_WAVE_COLUMNS: usize = 8192;
/// Waveform lanes drawn: left and right.
pub(super) const MAX_WAVE_LANES: usize = 2;
/// Silence as a share of the lane height.
pub(super) const LANE_CENTER: f32 = 0.5;
/// Thinnest waveform mark, in pixels.
pub(super) const WAVE_MIN_MARK: f32 = 1.0;

/// Clip type tabs of the picker: glyph and tooltip.
pub(crate) const PICKER_TAB_AUDIO: &str = "Audio clips";
pub(crate) const PICKER_TAB_AUTOMATION: &str = "Automation clips";
pub(crate) const PICKER_TAB_PATTERNS: &str = "Patterns";
pub(super) const PICKER_TAB_STATE: &str = "clip-picker-tab";
pub(super) const PICKER_SCROLL_STATE: &str = "pattern-picker-scroll";
pub(super) const PICKER_LIST_ID: &str = "clip-picker-list";
pub(super) const PICKER_SOURCES_SCROLL_STATE: &str = "clip-picker-scroll";
/// Row of the picker's tabs, which spread over its width.
pub(crate) const PICKER_TABS_HEIGHT: f32 = 50.0;
pub(crate) const PICKER_TAB_INSET: f32 = 14.0;
pub(crate) const PICKER_TAB_GAP: f32 = 29.0;
/// A picker item, its distance from the panel edge and to the next item.
pub(crate) const PICKER_ITEM_WIDTH: f32 = 140.0;
pub(crate) const PICKER_ITEM_HEIGHT: f32 = 30.0;
pub(crate) const PICKER_ITEM_GAP: f32 = 2.0;
pub(crate) const PICKER_LIST_INSET: f32 = 3.0;
/// Width of the color bar at the left of a picker item.
pub(super) const PICKER_BAR_WIDTH: f32 = 3.0;
/// Left edge of an item's type icon, and the icon's gap to the name.
pub(super) const PICKER_ICON_INSET: f32 = 6.0;
pub(super) const PICKER_ICON_GAP: f32 = 4.0;
pub(super) const PICKER_TEXT_SIZE: f32 = 12.0;
/// Height of the name over a pattern's notes, and of the notes.
pub(super) const PICKER_TITLE_HEIGHT: f32 = 20.0;
pub(super) const PICKER_NOTES_HEIGHT: f32 = 8.0;
pub(super) const PICKER_NOTES_INSET: f32 = 3.0;
/// Scrollbar right of the items. The bar itself leaves space around its thumb.
pub(super) const PICKER_SCROLLBAR_LEFT: f32 = 146.0;
pub(super) const PICKER_SCROLLBAR_WIDTH: f32 = 16.0;
pub(crate) const PICKER_FOOTER_HEIGHT: f32 = 28.0;
pub(super) const PICKER_ADD_ID: &str = "picker-add-pattern";
pub(super) const PICKER_ADD_TIP: &str = "Next empty pattern";

/// Narrowest clip, in pixels, that shows its type icon.
pub(crate) const CLIP_MENU_MIN_WIDTH: f32 = 20.0;
/// Priority of canvas menus over other deferred elements.
pub(crate) const CLIP_MENU_PRIORITY: usize = 1;
/// Space kept between a canvas menu and the window edge.
pub(crate) const CLIP_MENU_MARGIN: f32 = 8.0;
/// Element id prefix of the picker's audio and automation rows.
pub(crate) const PICKER_ROW_ID: &str = "picker-row";
/// Pixels either side of a time marker that a click in its lane still hits.
pub(crate) const MARKER_HIT: f32 = 6.0;
/// Width of the flag a time marker draws in the marker lane.
pub(crate) const MARKER_FLAG_WIDTH: f32 = 6.0;
/// Widest marker name drawn, in pixels.
pub(crate) const MARKER_LABEL_WIDTH: f32 = 120.0;
/// Left edge of a marker's name, right of its flag.
pub(crate) const MARKER_NAME_INSET: f32 = 8.0;
/// Opacity of the time selection band on the ruler.
pub(crate) const LOOP_RULER_ALPHA: f32 = 0.55;
/// Opacity of the time selection shade over the clips.
pub(crate) const LOOP_GRID_ALPHA: f32 = 0.08;

/// The playlist menu's "Edit patterns in" submenu.
pub(crate) const EDIT_PATTERNS_IN: &str = "Edit patterns in";
/// "Edit patterns in" toggle: open the piano roll at the clicked time.
pub(crate) const SCROLL_TO_POSITION_ITEM: &str = "Scroll to position";
/// Its choices, in FL order.
pub(crate) const PATTERN_EDIT_TARGETS: [(PatternEditTarget, &str); 3] = [
    (PatternEditTarget::Automatic, "Automatic"),
    (PatternEditTarget::ChannelRack, "Channel rack"),
    (PatternEditTarget::PianoRoll, "Piano roll"),
];

/// Undo labels and menu entries of the arrangement tools.
pub(crate) const MAKE_UNIQUE: &str = "Make unique";
/// Audio clip menu entry that opens the clip channel's settings.
pub(crate) const CHANNEL_SETTINGS_ITEM: &str = "Channel settings";
/// Clip menu entry that auditions the clip.
pub(crate) const PREVIEW_ITEM: &str = "Preview";
/// Clip menu submenu and undo label that cut clips on a grid.
pub(crate) const CHOP_ITEM: &str = "Chop";
/// Its grids, in FL order.
pub(crate) const CHOP_GRIDS: [(studio_core::ChopGrid, &str); 3] = [
    (studio_core::ChopGrid::Bar, "Bar"),
    (studio_core::ChopGrid::Beat, "Beat"),
    (studio_core::ChopGrid::Step, "Step"),
];
/// Clip menu entry that renders the clip, or the selection, to audio.
pub(crate) const CONSOLIDATE_ITEM: &str = "Consolidate";
pub(crate) const SLIP: &str = "Slip";
pub(crate) const SELECT_SOURCE: &str = "Select source";
pub(crate) const SET_SOURCE: &str = "Change clip source";
pub(crate) const EDIT_PATTERN_ITEM: &str = "Edit pattern";
pub(crate) const EDIT_CLIP_ITEM: &str = "Edit";
pub(crate) const RENAME_CLIP_ITEM: &str = "Rename and recolor...";
pub(crate) const SELECT_SIMILAR_ITEM: &str = "Select all similar";
pub(crate) const DELETE_ITEM: &str = "Delete";
pub(crate) const RENAME_TRACK_ITEM: &str = "Rename and color...";
pub(crate) const TRACK_MODE_SUBMENU: &str = "Track mode";
pub(crate) const TRACK_ICON_SUBMENU: &str = "Change icon";
pub(crate) const TRACK_ICON: &str = "Track icon";
pub(crate) const AUTO_NAME_TRACK_ITEM: &str = "Auto name";
pub(crate) const AUTO_NAME_TRACK: &str = "Auto name track";
pub(crate) const GROUP_TRACK_ITEM: &str = "Group with above track";
pub(crate) const GROUP_TRACK: &str = "Group track";
pub(crate) const TRACK_MODES: [(studio_core::TrackMode, &str); 3] = [
    (studio_core::TrackMode::Normal, "Normal"),
    (studio_core::TrackMode::Audio, "Audio track"),
    (studio_core::TrackMode::Instrument, "Instrument track"),
];
pub(crate) const INSERT_TRACK_ITEM: &str = "Insert one";
pub(crate) const CLONE_TRACK_ITEM: &str = "Clone";
pub(crate) const DELETE_TRACK_ITEM: &str = "Delete track";
pub(crate) const RENAME_MARKER_ITEM: &str = "Rename...";
pub(crate) const LOOP_MARKER_ITEM: &str = "Loop to next marker";
/// Marker actions in the marker menu, FL's Skip and Pause.
pub(crate) const MARKER_ACTION_ITEMS: [(&str, studio_core::MarkerAction); 2] = [
    ("Skip to next marker", studio_core::MarkerAction::Skip),
    ("Pause", studio_core::MarkerAction::Pause),
];
pub(crate) const MARKER_ACTION: &str = "Change marker action";
/// The marker menu's time signature submenu, its "no change" entry and the
/// signatures it offers, as `(numerator, denominator)`.
pub(crate) const MARKER_SIGNATURE_SUBMENU: &str = "Time signature";
pub(crate) const MARKER_NO_SIGNATURE_ITEM: &str = "None";
pub(crate) const MARKER_SIGNATURES: [(u8, u8); 8] = [
    (2, 4),
    (3, 4),
    (4, 4),
    (5, 4),
    (6, 8),
    (7, 8),
    (9, 8),
    (12, 8),
];
pub(crate) const MARKER_SIGNATURE: &str = "Change marker time signature";
pub(crate) const INSERT_TRACK: &str = "Insert track";
pub(crate) const CLONE_TRACK: &str = "Clone track";
pub(crate) const DELETE_TRACK: &str = "Delete track";
pub(crate) const TRACK_MODE: &str = "Change track mode";
pub(crate) const ADD_MARKER: &str = "Add marker";
pub(crate) const DELETE_MARKER: &str = "Delete marker";
pub(crate) const TIME_SELECTION: &str = "Change time selection";
pub(crate) const TRACK_PROPERTIES: &str = "Track";
pub(crate) const MARKER_PROPERTIES: &str = "Marker";

/// Side of the square fade handles at an audio clip's top corners.
pub(crate) const FADE_HANDLE_SIZE: f32 = 6.0;
/// Narrowest clip, in pixels, that shows its fade handles. Closer ones would
/// cover each other.
pub(crate) const FADE_HANDLE_MIN_CLIP: f32 = 32.0;
/// Gap between a clip's top edge and its fade handles.
pub(crate) const FADE_HANDLE_INSET: f32 = 2.0;
/// Extra reach around a fade handle that still grabs it.
pub(crate) const FADE_HANDLE_SLOP: f32 = 2.0;
/// Width of the drawn fade curve.
pub(crate) const FADE_LINE_WIDTH: f32 = 1.25;
/// Opacity of the shade over the faded part of a clip.
pub(crate) const FADE_SHADE_ALPHA: f32 = 0.28;
/// Horizontal distance between fade curve samples, in pixels.
pub(crate) const FADE_STEP: f32 = 2.0;
pub(crate) const FADE: &str = "Fade";
pub(crate) const STRETCH: &str = "Stretch clip";
/// Width of the gain handle in the middle of an audio clip.
pub(crate) const GAIN_HANDLE_WIDTH: f32 = 14.0;
pub(crate) const GAIN_HANDLE_HEIGHT: f32 = 3.0;
/// Gap between the caption strip and the gain handle.
pub(crate) const GAIN_HANDLE_INSET: f32 = 2.0;
/// Extra reach around the gain handle that still grabs it.
pub(crate) const GAIN_HANDLE_SLOP: f32 = 2.0;
/// Narrowest clip, in pixels, that shows the gain handle.
pub(crate) const GAIN_HANDLE_MIN_CLIP: f32 = 64.0;
/// Gain change per pixel dragged, in millibels.
pub(crate) const GAIN_PER_PIXEL: f32 = 20.0;
/// Gain drags move in steps of this many millibels.
pub(crate) const GAIN_DRAG_STEP: f32 = 10.0;
/// Narrowest clip part, in pixels, that shows the gain readout.
pub(crate) const GAIN_LABEL_MIN_CLIP: f32 = 56.0;
pub(crate) const GAIN_LABEL_HEIGHT: f32 = 14.0;
pub(crate) const FADE_IN_CURVE_SUBMENU: &str = "Fade in curve";
pub(crate) const FADE_OUT_CURVE_SUBMENU: &str = "Fade out curve";
/// Opens the clip's file in the audio editor.
pub(crate) const EDIT_AUDIO_ITEM: &str = "Edit audio...";
pub(crate) const EDIT_PITCH_ITEM: &str = "Edit pitch...";
pub(crate) const CONVERT_TO_MIDI_ITEM: &str = "Convert to MIDI...";
pub(crate) const FADE_CURVES: [(studio_core::FadeCurve, &str); 5] = [
    (studio_core::FadeCurve::Linear, "Linear"),
    (studio_core::FadeCurve::EqualPower, "Equal power"),
    (studio_core::FadeCurve::Exponential, "Exponential"),
    (studio_core::FadeCurve::Logarithmic, "Logarithmic"),
    (studio_core::FadeCurve::SCurve, "S-curve"),
];
pub(crate) const STRETCH_SUBMENU: &str = "Stretch and pitch";
/// Clip menu stretch entries: label and the ratio applied on top of the
/// current one.
pub(crate) const STRETCH_STEPS: [(&str, f64); 2] = [("Stretch x2", 2.0), ("Stretch x0.5", 0.5)];
/// Clip menu pitch entries: label and cents added.
pub(crate) const PITCH_STEPS: [(&str, i16); 4] = [
    ("Pitch +1 semitone", 100),
    ("Pitch -1 semitone", -100),
    ("Pitch +10 cents", 10),
    ("Pitch -10 cents", -10),
];
pub(crate) const FIT_TO_TEMPO_ITEM: &str = "Fit length to tempo grid";
pub(crate) const TEMPO_SUBMENU: &str = "Clip tempo";
/// Stretches the clip from its own tempo to the project's.
pub(crate) const FOLLOW_TEMPO_ITEM: &str = "Follow project tempo";
pub(crate) const DETECT_TEMPO_ITEM: &str = "Detect tempo";
pub(crate) const PROJECT_TEMPO_ITEM: &str = "Recorded at project tempo";
/// Clip menu entries that fix a tempo read an octave off.
pub(crate) const TEMPO_FACTORS: [(&str, f64); 2] = [("Double tempo", 2.0), ("Halve tempo", 0.5)];
pub(crate) const TYPE_TEMPO_ITEM: &str = "Set tempo...";
pub(crate) const UNKNOWN_TEMPO: &str = "Tempo not set";
pub(crate) const CLIP_TEMPO: &str = "Change clip tempo";
/// Clip fields of the audio properties popover.
pub(crate) const GAIN_FIELD: &str = "Clip gain (dB)";
pub(crate) const TEMPO_FIELD: &str = "Clip tempo (BPM, empty if unknown)";
pub(crate) const RESET_STRETCH_ITEM: &str = "Reset stretch and pitch";
/// Plays the clip's sample backwards.
pub(crate) const REVERSE_ITEM: &str = "Reverse";
/// Ties the clip's speed to its pitch, like a tape machine.
pub(crate) const VARISPEED_ITEM: &str = "Varispeed (pitch changes speed)";
/// Stretches by resampling, so the length also changes the pitch.
pub(crate) const RESAMPLE_ITEM: &str = "Resample (stretch changes pitch)";
pub(crate) const GAIN_SUBMENU: &str = "Gain";
/// Clip menu gain entries: label and millibels added.
pub(crate) const GAIN_STEPS: [(&str, i16); 4] = [
    ("Gain +3 dB", 300),
    ("Gain -3 dB", -300),
    ("Gain +1 dB", 100),
    ("Gain -1 dB", -100),
];
pub(crate) const RESET_GAIN_ITEM: &str = "Reset gain";
pub(crate) const GAIN: &str = "Change clip gain";

/// Picker pattern menu entries.
pub(crate) const PICKER_RENAME_ITEM: &str = "Rename...";
pub(crate) const PICKER_TRANSPOSE_SUBMENU: &str = "Transpose";
pub(crate) const PICKER_DELETE_ITEM: &str = "Delete";
/// Undo label of a picker transpose.
pub(crate) const PICKER_TRANSPOSE_LABEL: &str = "Transpose pattern";
/// Transpose choices: an octave or a semitone either way.
pub(crate) const PICKER_TRANSPOSE_STEPS: [(&str, i8); 4] = [
    ("Up an octave", 12),
    ("Up a semitone", 1),
    ("Down a semitone", -1),
    ("Down an octave", -12),
];
