//! Parameter editor labels and layout constants.

/// Editor widths for each layout width hint.
pub(super) const NARROW_WIDTH: f32 = 500.0;
pub(super) const MEDIUM_WIDTH: f32 = 680.0;
pub(super) const WIDE_WIDTH: f32 = 900.0;
/// Width of one knob, fader or step display with its name.
pub(super) const CELL_WIDTH: f32 = 68.0;
/// Width of a choice dropdown.
pub(super) const CHOICE_WIDTH: f32 = 118.0;
/// A dropdown whose choices all have at most this many characters is as
/// narrow as a knob's cell.
pub(super) const SHORT_CHOICE_CHARS: usize = 5;
pub(super) const GAP: f32 = 8.0;
/// Gap between controls inside a section.
pub(super) const CONTROL_GAP: f32 = 4.0;
pub(super) const SECTION_PADDING: f32 = 6.0;
pub(super) const SECTION_CORNER: f32 = 2.0;
pub(super) const SECTION_BORDER: f32 = 1.0;
/// The padding around an editor, so the page is the editor's width less
/// twice this.
pub(super) const DIALOG_INSET: f32 = 16.0;
/// Sections no wider than this, without pictures, stack into a side column.
pub(super) const SIDE_MAX: f32 = 160.0;
/// How much taller than its row a side column may grow, as a share.
pub(super) const STACK_SLACK: f32 = 0.25;
/// How far past the page a row may run before it wraps, as a share; its
/// sections squeeze toward their narrowest instead.
pub(super) const SQUEEZE: f32 = 0.12;
/// Narrowest grid column of controls; `CELL_WIDTH` is the natural one.
pub(super) const CELL_MIN_WIDTH: f32 = 60.0;
/// Widest grid column, so a few knobs under a wide picture stay together.
pub(super) const CELL_MAX_WIDTH: f32 = 96.0;
/// Rough width of one character of a name, to size headings and switches.
pub(super) const CHAR_WIDTH: f32 = 6.0;
/// The same for a name of wide letters, such as "Low damping".
pub(super) const WIDE_CHAR_WIDTH: f32 = 7.0;
/// Diameter of a large knob (the theme's `knob_large`).
pub(super) const KNOB_DIAMETER: f32 = 36.0;
/// Height of a compact LCD and of a small dropdown.
pub(super) const LCD_HEIGHT: f32 = 16.0;
pub(super) const CHOICE_HEIGHT: f32 = 20.0;
/// Least height of the tab strip and page, below which the panel scrolls
/// as a whole.
pub(super) const BODY_MIN_HEIGHT: f32 = 320.0;
/// Height an editor leaves free in a window of its own, above and below.
pub(super) const DIALOG_CHROME: f32 = 2.0 * (16.0 + DIALOG_INSET + 1.0);
/// Least height of Tideline's graph, chips and band controls together.
pub(super) const TIDELINE_MIN_HEIGHT: f32 = 460.0;
/// The scrolling content of an editor panel.
pub(super) const PANE_ID: &str = "editor-pane";
/// How narrow a page is drawn, as a share of its own width, before the panel
/// scrolls sideways.
pub(super) const PAGE_SQUEEZE: f32 = 0.9;
/// Change of the wanted height too small to follow, in pixels.
pub(super) const FIT_SLACK: f32 = 0.5;
pub(super) const BODY_ID: &str = "param-body";
/// Everything on the open page, for tests to measure.
pub(super) const PAGE_ID: &str = "param-page";
pub(super) const TABS_ID: &str = "param-tabs";
/// Fader height of a slider control.
pub(super) const SLIDER_HEIGHT: f32 = 84.0;
/// Visualizer display: log-spaced bands, panel sizes and strokes.
pub(super) const VISUAL_BANDS: usize = 72;
pub(super) const VISUAL_HEIGHT: f32 = 140.0;
pub(super) const LEVEL_METER_WIDTH: f32 = 48.0;
/// Spacing of the level guides behind a spectrum, in dB.
pub(super) const LEVEL_GUIDE_DB: f32 = 12.0;
pub(super) const METER_GAP: f32 = 4.0;
pub(super) const PEAK_ALPHA: f32 = 0.35;
pub(super) const SPECTROGRAM_HEIGHT: f32 = 180.0;
/// Spectrogram columns kept and shown.
pub(super) const SPECTROGRAM_COLUMNS: usize = 160;
/// The spectrum tilt turns around this frequency.
pub(super) const TILT_PIVOT_HZ: f32 = 1000.0;
pub(super) const LINE_WIDTH: f32 = 1.5;
/// Size of a curve display.
pub(super) const DISPLAY_WIDTH: f32 = 272.0;
pub(super) const DISPLAY_HEIGHT: f32 = 64.0;
/// Narrowest a stretching picture is drawn.
pub(super) const DISPLAY_MIN_WIDTH: f32 = 150.0;
/// Most a picture grows taller to fill its section, as a multiple of its
/// own height.
pub(super) const PICTURE_STRETCH: f32 = 2.0;
/// Width of a waveform cycle display, and its narrowest.
pub(super) const WAVE_WIDTH: f32 = 136.0;
pub(super) const WAVE_MIN_WIDTH: f32 = 96.0;
/// Size of a step strip, and its narrowest.
pub(super) const STEPS_WIDTH: f32 = 560.0;
pub(super) const STEPS_MIN_WIDTH: f32 = 320.0;
pub(super) const STEPS_HEIGHT: f32 = 72.0;
/// Height of a keyboard strip.
pub(super) const KEYS_HEIGHT: f32 = 36.0;
/// Height of a sample overview.
pub(super) const SAMPLE_HEIGHT: f32 = 72.0;
/// Height of a live analyzer, taller than other displays.
pub(super) const ANALYZER_HEIGHT: f32 = 120.0;
/// How often an open analyzer repaints.
pub(super) const ANALYZER_REFRESH: std::time::Duration = std::time::Duration::from_millis(33);
/// On and off switch.
pub(super) const LED_SIZE: f32 = 10.0;
pub(super) const LED_CORNER: f32 = 1.5;
pub(super) const TOGGLE_ID: &str = "param-toggle";
pub(super) const ENABLE_ID: &str = "param-enable";
pub(super) const CHOICE_ID: &str = "param-choice";
pub(super) const LCD_ID: &str = "param-lcd";
pub(super) const AUTOMATE_ID: &str = "param-automate";
/// Characters an LCD reserves.
pub(super) const LCD_CHARS: usize = 6;
/// Steps across the range when an LCD shows a continuous parameter.
pub(super) const LCD_CONTINUOUS_STEPS: f64 = 100.0;
/// Wrapper bar: height, glyph buttons and title.
pub(super) const BAR_HEIGHT: f32 = 26.0;
pub(super) const BAR_PADDING: f32 = 4.0;
pub(super) const GLYPH_BUTTON: f32 = 20.0;
pub(super) const GLYPH_SIZE: f32 = 12.0;
pub(super) const GLYPH_CORNER: f32 = 1.5;
pub(super) const DETACH_ID: &str = "plugin-detach";
/// Line height of a parameter name.
pub(super) const NAME_LINE: f32 = 16.0;
/// Most lines a parameter name may wrap to.
pub(super) const NAME_LINES: usize = 2;
pub(super) const PARAM_ID: &str = "param";
/// Closest two crossover handles can be dragged, in shares of the plot. A
/// little over the ratio of 1.25 band splitters keep between crossovers.
pub(super) const SPLIT_SPACING: f32 = 0.033;
/// Height of the crossover handles on the plot.
pub(super) const SPLIT_HANDLE_Y: f32 = 0.5;
pub(super) const SPLIT_HANDLES_ID: &str = "param-splits";
/// Element id of a curve's draggable points.
pub(super) const POINT_HANDLES_ID: &str = "param-points";
/// Undo label of a dragged curve point.
pub(super) const POINT_MOVE_LABEL: &str = "Move curve point";
/// Between the two values a dragged point's hint names.
pub(super) const POINT_TEXT_SEPARATOR: &str = ", ";
pub(super) const REMOVED: &str = "This instrument or effect was removed.";
pub(super) const LOADING: &str = "Loading parameters...";
pub(super) const NO_PARAMS: &str = "This plugin has no parameters.";
pub(super) const NOT_INSTALLED: &str =
    "This plugin is not installed. Its settings stay in the project and load again once it is.";
pub(super) const PLUGIN_WINDOW_TOOLTIP: &str = "Plugin editor";
pub(super) const PRESET_MENU: &str = "preset-menu";
pub(super) const PRESET_MENU_WIDTH: f32 = 168.0;
pub(super) const PRESET_MENU_HEIGHT: f32 = 320.0;
pub(super) const PRESETS_LABEL: &str = "Presets";
pub(super) const MODIFIED_MARK: &str = " *";
pub(super) const PREVIOUS_TOOLTIP: &str = "Previous preset";
pub(super) const NEXT_TOOLTIP: &str = "Next preset";
pub(super) const MENU_TOOLTIP: &str = "Choose a preset";
pub(super) const SAVE: &str = "Save preset as...";
pub(super) const LOAD: &str = "Load preset file...";
pub(super) const NO_PRESETS: &str = "No presets for this plugin yet";
pub(super) const LOAD_SAMPLE: &str = "Load sample";
pub(super) const LOAD_SAMPLE_TOOLTIP: &str = "Load sample";
/// Filament's load button, and what its row shows before a file is loaded.
pub(super) const LOAD_RESYNTHESIS: &str = "Load audio or picture";
pub(super) const LOAD_RESYNTHESIS_TOOLTIP: &str =
    "Resynthesize an audio file, or play a PNG picture as a spectrum";
pub(super) const NO_RESYNTHESIS: &str = "No file";
/// The same row while a file is analyzed, followed by its name.
pub(super) const ANALYZING: &str = "Analyzing";
pub(super) const ANALYSIS_ID: &str = "resynthesis-progress";
pub(super) const ANALYSIS_WIDTH: f32 = 120.0;
pub(super) const LOAD_WAVETABLE: &str = "Load wavetable";
pub(super) const LOAD_WAVETABLE_TOOLTIP: &str = "Load wavetable";
pub(super) const CLEAR_WAVETABLE: &str = "Clear";
pub(super) const CLEAR_WAVETABLE_TOOLTIP: &str = "Clear wavetable";
/// The oscillators that import files, in blob order: Prism's, and Wavetable's.
pub(super) const PRISM_OSCILLATORS: [&str; 2] = ["A", "B"];
pub(super) const WAVETABLE_OSCILLATORS: [&str; 2] = ["1", "2"];
pub(super) const WAVETABLE_ROW_ID: &str = "wavetable-file";
pub(super) const WAVETABLE_LOAD_ID: &str = "wavetable-file-load";
pub(super) const WAVETABLE_CLEAR_ID: &str = "wavetable-file-clear";
pub(super) const SAMPLE_NAME_ID: &str = "sampler-file";
pub(super) const EDIT_SAMPLE_ID: &str = "sampler-edit";
pub(super) const EDIT_SAMPLE: &str = "Edit";
pub(super) const EDIT_SAMPLE_TOOLTIP: &str = "Edit sample";
pub(super) const EDIT_PITCH_ID: &str = "sampler-pitch";
pub(super) const EDIT_PITCH: &str = "Pitch";
pub(super) const EDIT_PITCH_TOOLTIP: &str = "Edit the notes sung in the sample";
pub(super) const ATLAS_LAYER_ID: &str = "atlas-layer";
pub(super) const ATLAS_MENU_WIDTH: f32 = 220.0;
pub(super) const ATLAS_LAYER_TOOLTIP: &str = "Layer patch";
pub(super) const ATLAS_EMPTY: &str = "Empty";
pub(super) const ATLAS_LOAD_FILE: &str = "Load SFZ or SF2 file...";
pub(super) const ATLAS_CLEAR: &str = "Empty layer";
pub(super) const ATLAS_NEXT_PRESET: &str = "Next SF2 preset";
pub(super) const ATLAS_PREVIOUS_PRESET: &str = "Previous SF2 preset";
pub(super) const ATLAS_PICK_PROMPT: &str = "Load Atlas patch";
pub(super) const ATLAS_NOT_PATCH: &str = "Atlas loads .sfz and .sf2 files.";

/// Label of layer `index` (from 0) with its patch.
pub(super) fn atlas_layer_label(index: usize, patch: &str) -> String {
    format!("Layer {}: {patch}", index + 1)
}
pub(super) const NEW_PRESET_FILE: &str = "My preset.ospreset";

// Loop Slicer and Drum Pads rows.
pub(super) const LOAD_LOOP: &str = "Load loop";
pub(super) const LOAD_LOOP_TOOLTIP: &str = "Load loop";
pub(super) const DUMP_SLICES: &str = "Dump to piano roll";
pub(super) const DUMP_SLICES_TOOLTIP: &str = "Dump slices";
pub(super) const SHUFFLE_SLICES: &str = "Dump shuffled";
pub(super) const SHUFFLE_SLICES_TOOLTIP: &str =
    "Dump the slices in a random order, a new one each click";
pub(super) const CUT_LOOP: &str = "Slice";
pub(super) const CUT_LOOP_TOOLTIP: &str = "Cut the loop into slices again";
pub(super) const CUT_TRANSIENTS: &str = "At transients";
pub(super) const CUT_SYLLABLES: &str = "At syllables";
/// Beat lengths the slice menu offers.
pub(super) const CUT_BEATS: [(&str, f64); 5] = [
    ("Every 1/4 beat", 0.25),
    ("Every 1/2 beat", 0.5),
    ("Every beat", 1.0),
    ("Every 2 beats", 2.0),
    ("Every 4 beats", 4.0),
];
/// Equal parts the slice menu offers.
pub(super) const CUT_PARTS: [(&str, u32); 4] = [
    ("4 equal parts", 4),
    ("8 equal parts", 8),
    ("16 equal parts", 16),
    ("32 equal parts", 32),
];
pub(super) const PLACE_SLICE: &str = "To playlist";
pub(super) const PLACE_SLICE_TOOLTIP: &str =
    "Place the selected slice at the playhead as an audio clip";
pub(super) const SENSITIVITY: &str = "Sensitivity";
pub(super) const SENSITIVITY_ID: &str = "slicer-sensitivity";
pub(super) const SHORTEST: &str = "Min length";
pub(super) const SHORTEST_ID: &str = "slicer-shortest";
/// Longest minimum slice length the knob reaches, in seconds.
pub(super) const SHORTEST_MAX_SECS: f64 = 1.0;
pub(super) const SLICER_WAVE_ID: &str = "slicer-wave";
pub(super) const SLICER_WAVE_HEIGHT: f32 = 110.0;
/// Pixels either side of a marker that grab it.
pub(super) const MARKER_GRAB: f32 = 5.0;
/// Slices on each tab of the slicer's layout, after the main tab.
pub(super) const SLICES_PER_TAB: usize = 16;
pub(super) const MARKER_HINT: &str = "Drag a marker to move it, double-click to add one, \
     Alt-click to remove one. Click a slice for its settings.";
pub(super) const MARKERS_FULL: &str = "A loop holds at most 64 slices";
pub(super) const NO_LOOP: &str = "No loop loaded";
pub(super) const SLICES_SUFFIX: &str = "slices";
pub(super) const SLICER_ROW_ID: &str = "slicer-file";
pub(super) const PAD_CELL_ID: &str = "drum-pad";
pub(super) const PAD_BUTTON_ID: &str = "drum-pad-load";
pub(super) const PAD_TOOLTIP: &str = "Choose pad sample";
pub(super) const EMPTY_PAD: &str = "empty";
pub(super) const LOAD_PAD: &str = "Load pad sample";
pub(super) const NOT_A_CHANNEL: &str = "Sample kits play on instrument channels only";

// Live readouts, such as the tuner's note.
/// How often the editor repaints while it shows a readout.
pub(super) const READOUT_REFRESH: std::time::Duration = std::time::Duration::from_millis(50);
pub(super) const NO_PITCH: &str = "--";
/// Width and height of the cents meter.
pub(super) const METER_WIDTH: f32 = 240.0;
pub(super) const METER_HEIGHT: f32 = 10.0;
/// Width of the meter's center line and pitch marker.
pub(super) const METER_LINE: f32 = 2.0;
pub(super) const METER_MARKER: f32 = 6.0;
/// Cents from the note at either end of the meter.
pub(super) const METER_SPAN_CENTS: f32 = 50.0;
/// Cents within which the marker shows the note as in tune.
pub(super) const IN_TUNE_CENTS: f32 = 3.0;
/// Divisions of the cents meter, 10 cents each.
pub(super) const PITCH_METER_TICKS: usize = 10;
/// Width of a big note name.
pub(super) const PITCH_NOTE_WIDTH: f32 = 72.0;
pub(super) const HEARD_CAPTION: &str = "Heard";
pub(super) const TARGET_CAPTION: &str = "Target";
pub(super) const SHIFT_CAPTION: &str = "Shift";
/// The pitch corrector's note keyboard.
pub(super) const PITCH_KEY_ID: &str = "pitch-key";
pub(super) const WHITE_KEY_WIDTH: f32 = 30.0;
pub(super) const WHITE_KEY_HEIGHT: f32 = 84.0;
pub(super) const BLACK_KEY_WIDTH: f32 = 20.0;
pub(super) const BLACK_KEY_HEIGHT: f32 = 52.0;
pub(super) const KEY_LAMP_SIZE: f32 = 6.0;
/// Border width of the key the input is heard on.
pub(super) const KEY_RING: f32 = 2.0;
pub(super) const TOGGLE_NOTE_LABEL: &str = "Toggle scale note";
pub(super) const KEYBOARD_HINT: &str =
    "Click a key to allow or skip that note. Lit keys are in the scale.";

/// Width of one gain meter; it is `METER_HEIGHT` tall.
pub(super) const GAIN_METER_WIDTH: f32 = 120.0;
/// dB at either end of a gain meter: reduction fills left of center, boost right.
pub(super) const GAIN_METER_SPAN_DB: f32 = 24.0;
/// How strong the tuner's in-tune band is under the marker.
pub(super) const IN_TUNE_ALPHA: f32 = 0.35;

/// Text of a gain meter reading.
pub(super) fn gain_detail(db: f32) -> String {
    format!("{db:+.1} dB")
}

/// Cents and frequency of a pitch reading.
pub(super) fn pitch_detail(cents: f32, frequency: f32) -> String {
    format!("{cents:+.1} ct   {frequency:.1} Hz")
}
/// Effect graphs: the square size of transfer and shape graphs, and the
/// height of response and time graphs.
pub(super) const GRAPH_SQUARE: f32 = 120.0;
pub(super) const GRAPH_HEIGHT: f32 = 120.0;
pub(super) const GRAPH_TIME_HEIGHT: f32 = 88.0;
/// Guide spacing of a transfer graph, in dB.
pub(super) const TRANSFER_GRID_DB: f64 = 12.0;
/// Guide spacing as a share of a graph: quarters and the centre.
pub(super) const GRAPH_QUARTER: f64 = 0.25;
pub(super) const GRAPH_HALF: f64 = 0.5;
/// Frequency guides of a response graph sit a decade apart.
pub(super) const DECADE: f64 = 10.0;
/// Decibels per decade of linear gain.
pub(super) const DB_PER_DECADE: f32 = 20.0;
/// Effect meter strip: the meters' length, the cell around each, and the
/// gain reduction a full bar shows, in dB.
pub(super) const METER_LENGTH: f32 = 84.0;
pub(super) const METER_STRIP_HEIGHT: f32 = 120.0;
pub(super) const METER_CELL_WIDTH: f32 = 48.0;
pub(super) const METER_CELL_GAP: f32 = 2.0;
pub(super) const METER_BAR_THICKNESS: f32 = 8.0;
pub(super) const STEREO_BAR_LENGTH: f32 = 112.0;
pub(super) const REDUCTION_RANGE_DB: f32 = 24.0;
pub(super) const PERCENT: f32 = 100.0;
/// Effect meter names and element ids.
pub(super) const METER_IN: &str = "In";
pub(super) const METER_OUT: &str = "Out";
pub(super) const METER_REDUCTION: &str = "GR";
pub(super) const METER_CORRELATION: &str = "Correlation";
pub(super) const METER_STEREO_WIDTH: &str = "Width";
pub(super) const METER_IN_ID: &str = "effect-meter-in";
pub(super) const METER_OUT_ID: &str = "effect-meter-out";

// Preset browser, A/B compare and randomize in the wrapper bar.
pub(super) const BROWSE_ID: &str = "preset-browse";
pub(super) const BROWSE_TOOLTIP: &str = "Browse presets";
pub(super) const SAVE_FILE: &str = "Save to file...";
pub(super) const FAVOURITE_MARK: &str = "* ";
pub(super) const PRESET_SEARCH_ID: &str = "preset-search";
pub(super) const PRESET_SEARCH: &str = "Search presets";
pub(super) const PRESET_LIST_ID: &str = "preset-list";
pub(super) const PRESET_ROW_ID: &str = "preset-row";
pub(super) const PRESET_STAR_ID: &str = "preset-star";
pub(super) const PRESET_RENAME_ID: &str = "preset-rename";
pub(super) const PRESET_DELETE_ID: &str = "preset-delete";
pub(super) const PRESET_CHIP_ID: &str = "preset-chip";
pub(super) const PRESET_LIST_HEIGHT: f32 = 220.0;
pub(super) const PRESET_ROW_HEIGHT: f32 = 22.0;
pub(super) const PRESET_TAGS_WIDTH: f32 = 150.0;
/// Most tag chips the browser shows.
pub(super) const MAX_TAG_CHIPS: usize = 10;
pub(super) const CHIP_ALL: &str = "All";
pub(super) const CHIP_FAVOURITES: &str = "Favourites";
pub(super) const CHIP_FACTORY: &str = "Factory";
pub(super) const CHIP_USER: &str = "User";
pub(super) const NO_MATCHES: &str = "No presets match";
pub(super) const STAR_TOOLTIP: &str = "Favourite";
pub(super) const RENAME_TOOLTIP: &str = "Rename";
pub(super) const DELETE_TOOLTIP: &str = "Delete";
pub(super) const CONFIRM_DELETE: &str = "Delete?";
pub(super) const CONFIRM_DELETE_ID: &str = "preset-delete-confirm";
pub(super) const SAVE_NAME: &str = "Preset name";
pub(super) const SAVE_TAGS: &str = "Tags, comma separated";
pub(super) const SAVE_BUTTON_ID: &str = "preset-save";
pub(super) const SAVE_BUTTON: &str = "Save";
pub(super) const SAVE_CANCEL_ID: &str = "preset-save-cancel";
pub(super) const SAVE_CANCEL: &str = "Cancel";
pub(super) const SAVED_PREFIX: &str = "Saved preset";
pub(super) const DELETED_PREFIX: &str = "Deleted preset";
pub(super) const COMPARE_A_ID: &str = "preset-compare-a";
pub(super) const COMPARE_B_ID: &str = "preset-compare-b";
pub(super) const COMPARE_COPY_ID: &str = "preset-compare-copy";
pub(super) const COMPARE_A: &str = "A";
pub(super) const COMPARE_B: &str = "B";
pub(super) const COMPARE_COPY: &str = ">";
pub(super) const COMPARE_TOOLTIP: &str = "Compare: switch to this slot";
pub(super) const COMPARE_COPY_TOOLTIP: &str = "Copy this slot to the other";
pub(super) const RANDOM_ID: &str = "preset-random";
pub(super) const RANDOM_LABEL: &str = "Rnd";
pub(super) const RANDOM_TOOLTIP: &str = "Randomize (levels stay put)";
pub(super) const RANDOM_SUBTLE: &str = "Subtle";
pub(super) const RANDOM_WILD: &str = "Wild";
pub(super) const TEXT_BUTTON_WIDTH: f32 = 20.0;
pub(super) const RANDOM_WIDTH: f32 = 44.0;

/// Height of a curve the user draws on, taller than a picture.
pub(super) const EDITABLE_HEIGHT: f32 = 96.0;
/// How to draw on an editable curve.
pub(super) const EDITABLE_HINT: &str = "Click to add or move a point, Alt-click to remove one";
/// Shown when a drawn curve would not fit.
pub(super) const EDITABLE_FULL: &str = "This curve holds no more points";
/// Height of a wavetable's frame stack.
pub(super) const FRAMES_HEIGHT: f32 = 120.0;
pub(super) const FRAMES_CORNER: f32 = 2.0;
/// Margin around a frame stack, as a share of its box.
pub(super) const FRAMES_INSET: f32 = 0.04;
/// How far right and up the back frame sits from the front one.
pub(super) const FRAMES_SHIFT: [f32; 2] = [0.24, 0.5];
/// Height of a full-scale sample.
pub(super) const FRAMES_SWING: f32 = 0.2;
/// Opacity of the frames at the front and the back.
pub(super) const FRAMES_FRONT_ALPHA: f32 = 0.55;
pub(super) const FRAMES_BACK_ALPHA: f32 = 0.2;
/// Gap from a frame's end to the position rail, and the marker's side.
pub(super) const FRAMES_RAIL_GAP: f32 = 0.015;
pub(super) const FRAMES_MARKER: f32 = 6.0;

// Slackline's curve editor and slot banks.
pub(super) const CURVE_PLOT_ID: &str = "slackline-curve";
pub(super) const CURVE_HEIGHT: f32 = 220.0;
/// Space between the plot's frame and its axes, so end points can be grabbed.
pub(super) const CURVE_INSET: f32 = 8.0;
pub(super) const CURVE_POINT: f32 = 8.0;
/// Side of the handle in the middle of a segment, which bends it.
pub(super) const CURVE_BEND: f32 = 5.0;
/// Pixels from a point or a bend handle that grab it.
pub(super) const CURVE_GRAB: f32 = 8.0;
/// Narrowest and flattest segments that get a bend handle, in pixels.
pub(super) const CURVE_BEND_SPAN: f32 = 24.0;
/// Pixels of a vertical drag from straight to the strongest bend.
pub(super) const CURVE_BEND_TRAVEL: f32 = 120.0;
/// Straight pieces a bent segment is drawn with.
pub(super) const CURVE_BEND_STEPS: usize = 24;
pub(super) const CURVE_FILL_ALPHA: f32 = 0.18;
pub(super) const CURVE_PLAYHEAD_DOT: f32 = 8.0;
/// Lines of the unsnapped grid: beats across, quarters up.
pub(super) const CURVE_GUIDES: u32 = 4;
/// Grid choices: label and divisions of the cycle, `None` for off. The
/// triplet grids sit after the straight ones.
pub(super) const CURVE_GRIDS: [(&str, Option<u32>); 8] = [
    ("Off", None),
    ("1/4", Some(4)),
    ("1/8", Some(8)),
    ("1/16", Some(16)),
    ("1/32", Some(32)),
    ("1/6", Some(6)),
    ("1/12", Some(12)),
    ("1/24", Some(24)),
];
/// The grid a new editor snaps to: sixteenths of the cycle.
pub(super) const CURVE_GRID_DEFAULT: usize = 3;
pub(super) const CURVE_GRID_ID: &str = "slackline-grid";
pub(super) const CURVE_SNAP: &str = "Snap";
pub(super) const CURVE_LANE_ID: &str = "slackline-lane";
pub(super) const CURVE_TIME: &str = "Time";
pub(super) const CURVE_VOLUME: &str = "Volume";
pub(super) const CURVE_RESET_ID: &str = "slackline-reset";
pub(super) const CURVE_RESET: &str = "Reset slot";
pub(super) const CURVE_RESET_TOOLTIP: &str = "Put this slot's factory curve back";
pub(super) const CURVE_TIME_HINT: &str = "Top is live, bottom is one cycle ago. Flat plays at \
     normal speed, falling slows down or reverses, a step down repeats.";
pub(super) const CURVE_VOLUME_HINT: &str = "Top is full volume, bottom is silence.";
pub(super) const CURVE_HINT: &str = "Click to add a point and drag to move it. Drag a square to \
     bend a line. Alt-click removes a point or a bend.";
pub(super) const SLOT_CELL_ID: &str = "slackline-slot";
pub(super) const SLOT_COLUMNS: u16 = 18;
pub(super) const SLOT_CELL_HEIGHT: f32 = 40.0;
/// Line height of a slot's number, above its picture.
pub(super) const SLOT_NUMBER_LINE: f32 = 13.0;
pub(super) const SLOT_INSET: f32 = 3.0;

/// Name of slot `index` (from 0) for screen readers.
pub(super) fn slot_label(lane: &str, index: usize) -> String {
    format!("{lane} slot {}", index + 1)
}

/// Right-click entries of a control inside a chain, with the macro each
/// gives it to, from 0. The last frees it.
pub(super) const MACRO_ACTIONS: [(&str, Option<usize>); 9] = [
    ("Map to macro 1", Some(0)),
    ("Map to macro 2", Some(1)),
    ("Map to macro 3", Some(2)),
    ("Map to macro 4", Some(3)),
    ("Map to macro 5", Some(4)),
    ("Map to macro 6", Some(5)),
    ("Map to macro 7", Some(6)),
    ("Map to macro 8", Some(7)),
    ("Free from its macro", None),
];

// Harmonizer lanes.
pub(super) const HARMONY_SELECTOR: &str = "harmony-lanes";
pub(super) const LEAD: &str = "Lead";
pub(super) const LANE_WIDTH: f32 = 560.0;
pub(super) const LANE_HEIGHT: f32 = 10.0;
/// Width of the pill at a lane's pitch, and of the octave and lead lines.
pub(super) const LANE_PILL: f32 = 16.0;
pub(super) const LANE_LINE: f32 = 1.0;
pub(super) const LANE_NAME_WIDTH: f32 = 48.0;
pub(super) const LANE_NOTE_WIDTH: f32 = 32.0;
/// MIDI keys at the ends of a lane, C1 to C8, with a line every octave.
pub(super) const LANE_LOW_KEY: u8 = 24;
pub(super) const LANE_HIGH_KEY: u8 = 108;
pub(super) const LANE_KEYS_PER_LINE: usize = 12;
pub(super) const CENTS_PER_KEY: f32 = 100.0;

/// Label of harmony voice `index`, from 0.
pub(super) fn voice_label(index: usize) -> String {
    format!("Voice {}", index + 1)
}
