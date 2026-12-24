//! Channel rack labels, controls and dimensions.

use studio_core::config::DEFAULT_CHANNEL_COLOR;
use studio_core::{ArpChord, ArpDirection, Rgb};

pub(super) const KEY_CONTEXT: &str = "ChannelRack";
/// Name a screen reader speaks for the panel.
pub(super) const PANEL_LABEL: &str = "Channel rack";
pub(super) const PATTERN_LENGTH: &str = "Pattern length in steps";
/// Length readout tip while the pattern follows its notes.
pub(super) const PATTERN_LENGTH_AUTO: &str = "Pattern length in steps (auto)";
pub(super) const MENU_AUTO_LENGTH: &str = "Auto pattern length";
pub(super) const PAN: &str = "Pan";
pub(super) const VOLUME: &str = "Volume";
pub(super) const UNMUTED_HINT: &str = "Mute channel";
pub(super) const MUTED_HINT: &str = "Unmute channel";
pub(super) const SOLOED_HINT: &str = "End solo";
pub(super) const MIXER_TRACK: &str = "Mixer track";
pub(super) const CHANNEL_PREFIX: &str = "Sampler";
pub(super) const ADD_CHANNEL: &str = "Add channel";
pub(super) const ADD_MENU_SAMPLER: &str = "Sampler";
pub(super) const ADD_SAMPLE: &str = "Add sample channel";
pub(super) const REPLACE_SAMPLE: &str = "Replace channel sample";
pub(super) const PAINT_STEPS: &str = "Paint steps";
pub(super) const ERASE_STEPS: &str = "Erase steps";
pub(super) const CUT_STEPS: &str = "Cut steps";
pub(super) const PASTE_STEPS: &str = "Paste steps";
pub(super) const SHIFT_STEPS: &str = "Shift steps";
pub(super) const MOVE_CHANNELS: &str = "Move channels";
pub(super) const CLONE_CHANNELS: &str = "Clone channels";
pub(super) const DELETE_CHANNELS: &str = "Delete channels";
pub(super) const ROUTE_CHANNELS: &str = "Route channels";
pub(super) const SOLO_CHANNEL: &str = "Solo channel";
pub(super) const RESTORE_MUTES: &str = "Restore channel mutes";
/// Channel button: click opens the channel settings or plugin, Ctrl+click
/// previews the sound, right-click opens FL's channel operations menu.
pub(super) const NAME_HINT: &str = "Channel settings";
pub(super) const MENU_PIANO_ROLL: &str = "Piano roll";
pub(super) const MENU_RENAME: &str = "Rename...";
pub(super) const SELECT_HINT: &str = "Select channel";
pub(super) const MENU_GRAPH_EDITOR: &str = "Graph editor";
pub(super) const MENU_COLOR: &str = "Color";
pub(super) const MENU_RANDOM_COLOR: &str = "Random color";
pub(super) const MENU_ICON: &str = "Change icon";
pub(super) const SET_ICON: &str = "Change channel icon";
/// Rename field keys, as FL's name dialog: a random color, or the last one used.
pub(super) const RENAME_RANDOM_COLOR_KEY: &str = "f2";
pub(super) const RENAME_LAST_COLOR_KEY: &str = "f3";
pub(super) const MENU_FILL: &str = "Fill each";
pub(super) const MENU_FILL_ITEM: &str = "steps";
pub(super) const MENU_FILL_FROM: &str = "from step";
pub(super) const FILL_STEPS: &str = "Fill steps";
pub(super) const MENU_REVERSE: &str = "Reverse steps";
pub(super) const MENU_RANDOMIZE: &str = "Randomize steps";
pub(super) const REVERSE_STEPS: &str = "Reverse steps";
pub(super) const RANDOMIZE_STEPS: &str = "Randomize steps";
/// Share of steps a rack Randomize turns on.
pub(super) const RANDOM_STEP_DENSITY: f32 = 0.4;
pub(super) const MENU_LOOP: &str = "Channel steps";
pub(super) const MENU_LOOP_PATTERN: &str = "Pattern length";
/// Bar and beat loop lengths offered by the channel menu.
pub(super) const LOOP_BAR_CHOICES: [u32; 3] = [1, 2, 4];
pub(super) const LOOP_BEAT_CHOICES: [u32; 3] = [1, 2, 3];
pub(super) const LOOP_BAR: &str = "bar";
pub(super) const LOOP_BEAT: &str = "beat";
pub(super) const LOOP_STEP: &str = "step";
/// Channel settings Loop section: the loop length as Bar:Beat:Step.
pub(super) const SETTINGS_LOOP: &str = "Loop";
pub(super) const SETTINGS_LOOP_BAR: &str = "Bar";
pub(super) const SETTINGS_LOOP_BEAT: &str = "Beat";
pub(super) const SETTINGS_LOOP_STEP: &str = "Step";
pub(super) const SETTINGS_LOOP_HINT: &str =
    "Loop length in every pattern; all at 0 follows the pattern";
pub(super) const SET_LOOP: &str = "Change channel steps";
/// Channel loop lengths offered by the channel menu: odd counts make
/// polyrhythms against a 16-step pattern.
pub(super) const LOOP_CHOICES: [u32; 12] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16];
pub(super) const MENU_GROUP: &str = "Filter group";
pub(super) const MENU_GROUP_NONE: &str = "Unsorted";
pub(super) const SET_GROUP: &str = "Change filter group";
pub(super) const MENU_GROUP_SELECT: &str = "Select channels in";
pub(super) const MENU_GROUP_RENAME: &str = "Rename";
pub(super) const MENU_GROUP_DELETE: &str = "Delete group";
pub(super) const RENAME_GROUP: &str = "Rename filter group";
pub(super) const DELETE_GROUP: &str = "Delete filter group";
/// Filter groups the channel menu always offers, besides groups in use.
pub(super) const GROUP_CHOICES: [&str; 6] = ["Drums", "Bass", "Keys", "Leads", "FX", "Vocals"];
pub(super) const SET_COLOR: &str = "Color channels";
pub(super) const GRAPH_EDIT: &str = "Edit step values";
/// FL's "Fill each N steps" spacings as (every, first step), with the
/// off-beat fills that put claps on 2 and 4 or a hit on every third beat.
pub(super) const FILL_SPACINGS: [(u32, u32); 5] = [(2, 0), (4, 0), (8, 0), (4, 2), (8, 4)];
/// Channel colors offered by the channel menu, with their names.
pub(super) const CHANNEL_COLORS: [(&str, Rgb); 8] = [
    ("Grey", DEFAULT_CHANNEL_COLOR),
    ("Red", Rgb(0xb5_4a_4a)),
    ("Orange", Rgb(0xc0_7a_3a)),
    ("Yellow", Rgb(0xb8_a4_3c)),
    ("Green", Rgb(0x5a_9a_52)),
    ("Teal", Rgb(0x3e_94_8e)),
    ("Blue", Rgb(0x4a_6e_b0)),
    ("Purple", Rgb(0x8a_5a_b0)),
];
pub(super) const SWING: &str = "Swing";
pub(super) const SET_SWING: &str = "Change swing";
/// Swing knob readout scale.
pub(super) const PERCENT: f32 = 100.0;
pub(super) const GRAPH_TOGGLE: &str = "Graph editor";
pub(super) const GRAPH_TARGET: &str = "Graph editor target";
pub(super) const GRAPH_VELOCITY: &str = "Velocity";
pub(super) const GRAPH_PAN: &str = "Pan";
pub(super) const GRAPH_RELEASE: &str = "Release";
pub(super) const GRAPH_MOD_X: &str = "Mod X";
pub(super) const GRAPH_MOD_Y: &str = "Mod Y";
pub(super) const GRAPH_FINE_PITCH: &str = "Fine pitch";
pub(super) const GRAPH_NOTE: &str = "Note";
pub(super) const GRAPH_SHIFT: &str = "Shift";
pub(super) const GRAPH_SLIDE: &str = "Slide";
pub(super) const GRAPH_ACCENT: &str = "Accent";
/// A toggle lane bar at or above this height is on.
pub(super) const GRAPH_TOGGLE_ON: f32 = 0.5;
pub(super) const GRAPH_HINT: &str =
    "Step values: drag to draw, Ctrl+drag scales all, right-drag draws a ramp, Alt+click resets";
pub(super) const SETTINGS_SAMPLE: &str = "Sample";
pub(super) const SETTINGS_NO_SAMPLE: &str = "No sample. Drop one on the channel.";
pub(super) const SETTINGS_ROOT_KEY: &str = "Root key";
pub(super) const SET_ROOT_KEY: &str = "Change root key";
pub(super) const CHANNEL_OPTIONS: &str = "Channel options";
pub(super) const DISPLAY_FILTER: &str = "Display filter";
pub(super) const FILTER_ALL: &str = "All";
pub(super) const FILTER_UNSORTED: &str = "Unsorted";
pub(super) const MENU_ADD_SAMPLER: &str = "Add sampler channel";
pub(super) const MENU_CLONE: &str = "Clone selected";
pub(super) const MENU_DELETE: &str = "Delete selected";
pub(super) const MENU_MOVE_UP: &str = "Move selected up";
pub(super) const MENU_MOVE_DOWN: &str = "Move selected down";
pub(super) const MENU_RESAMPLE: &str = "Resample to audio";
pub(super) const MENU_RESAMPLE_REPLACE: &str = "Replace with audio";
pub(super) const MENU_ROUTE: &str = "Assign selected to free mixer tracks";
pub(super) const MENU_COPY: &str = "Copy steps";
pub(super) const MENU_CUT: &str = "Cut steps";
pub(super) const MENU_PASTE: &str = "Paste steps";
pub(super) const MENU_SHIFT_LEFT: &str = "Shift steps left";
pub(super) const MENU_SHIFT_RIGHT: &str = "Shift steps right";
pub(super) const NO_FREE_MIXER_TRACKS: &str = "There are too few free mixer tracks.";

pub(super) const GAP: f32 = 4.0;
/// Space above the first row.
pub(super) const LIST_PADDING: f32 = 18.0;
/// Columns of a row, left to right: mute light, knobs, mixer track, name,
/// selector and steps. Each gap is the space before the column it names.
pub(super) const ROW_PADDING: f32 = 12.0;
pub(super) const KNOBS_GAP: f32 = 4.0;
/// Diameter of `KnobSize::Compact`.
pub(super) const KNOB_SIZE: f32 = 16.0;
/// Space between the pan and the volume knob.
pub(super) const KNOB_GAP: f32 = 2.0;
pub(super) const TRACK_GAP: f32 = 7.0;
pub(super) const TRACK_WIDTH: f32 = 35.0;
pub(super) const TRACK_HEIGHT: f32 = 26.0;
pub(super) const NAME_GAP: f32 = 8.0;
pub(super) const NAME_WIDTH: f32 = 98.0;
pub(super) const NAME_HEIGHT: f32 = 27.0;
pub(super) const NAME_CORNER: f32 = 4.0;
pub(super) const SELECT_GAP: f32 = 10.0;
/// Left edge of the name column.
pub(super) const NAME_LEFT: f32 = ROW_PADDING
    + MUTE_SIZE
    + KNOBS_GAP
    + KNOB_SIZE * 2.0
    + KNOB_GAP
    + TRACK_GAP
    + TRACK_WIDTH
    + NAME_GAP;
/// Space before the area the steps scroll in, and inside it before the first.
pub(super) const STEPS_GAP: f32 = 5.0;
pub(super) const STEPS_PADDING: f32 = 4.0;
/// Left edge of the area the steps scroll in, level with the scrollbar in the
/// footer.
pub(super) const STEPS_LEFT: f32 = NAME_LEFT + NAME_WIDTH + SELECT_GAP + SELECT_WIDTH + STEPS_GAP;
/// Right of the steps: a gap, the vertical scrollbar and the panel edge. The
/// default panel has room for 16 steps and no part of the next.
pub(super) const STEPS_RIGHT: f32 = 19.0;
pub(super) const SCROLLBAR_WIDTH: f32 = 9.0;
pub(super) const SCROLLBAR_EDGE: f32 = 4.0;
/// Bar inside the scrollbar track, and the space on its outer side.
pub(super) const SCROLLBAR_THUMB: f32 = 7.0;
pub(super) const SCROLLBAR_INSET: f32 = 1.0;
/// Bar below the list with the "+" and the horizontal scrollbar.
pub(super) const FOOTER_HEIGHT: f32 = 28.0;
pub(super) const TYPE_GLYPH_SIZE: f32 = 11.0;
pub(super) const MUTE_SIZE: f32 = 10.0;
/// Channel selector: a thin upright pill right of the name.
pub(super) const SELECT_WIDTH: f32 = 10.0;
pub(super) const SELECT_HEIGHT: f32 = 28.0;
pub(super) const SELECT_CORNER: f32 = 2.0;
pub(super) const SELECT_INSET: f32 = 2.0;
pub(super) const SOLO_RING: f32 = 2.0;
pub(super) const MUTED_OPACITY: f32 = 0.5;
pub(super) const LED_THRESHOLD: f32 = 0.001;
/// Mute light outline and graph editor lines.
pub(super) const LINE_WIDTH: f32 = 1.0;
/// Line around the step the keyboard edits.
pub(super) const STEP_CURSOR_WIDTH: f32 = 2.0;
/// Hint bar text for the step under the cursor, before its number and state.
pub(super) const STEP_CURSOR_HINT: &str = "Step";
pub(super) const STEP_IS_ON: &str = "on";
pub(super) const STEP_IS_OFF: &str = "off";
pub(super) const STEP_GAP: f32 = 3.0;
/// Steps past a channel's loop are drawn faded.
pub(super) const STEP_OUTSIDE_LOOP_OPACITY: f32 = 0.35;
pub(super) const NAME_TEXT: f32 = 13.0;
/// Darkest name button, so every channel color reads as a tint.
pub(super) const NAME_LIGHTNESS: f32 = 0.73;
pub(super) const MINI_NOTE_HEIGHT: f32 = 4.0;
pub(super) const MIDI_MAX: u8 = 127;
pub(super) const STEP_VELOCITY: f32 = 1.0;

/// Title bar header controls. The title bar puts them this far from the left
/// edge of the rack.
pub(super) const HEADER_LEFT: f32 = 6.0;
pub(super) const HEADER_GAP: f32 = 6.0;
pub(super) const HEADER_GLYPH_SIZE: f32 = 11.0;
/// Graph editor toggle and "+" of the footer.
pub(super) const TOOL_GLYPH_SIZE: f32 = 14.0;
/// Display filter and pattern length.
pub(super) const HEADER_FIELD_HEIGHT: f32 = 24.0;
pub(super) const LENGTH_WIDTH: f32 = 36.0;
/// Space between the display filter and what follows it.
pub(super) const TITLE_GAP: f32 = 23.0;
/// From the left edge of the title to the swing knob.
pub(super) const TITLE_WIDTH: f32 = 94.0;
/// Narrowest display filter; below that the title bar clips its end, and the
/// panel menu has the graph editor and its target.
pub(super) const FILTER_MIN_WIDTH: f32 = 36.0;
/// How readily the title and then the gaps give way in a narrow panel,
/// against 1 for the display filter.
pub(super) const TITLE_SHRINK: f32 = 1000.0;
pub(super) const SPACE_SHRINK: f32 = 30.0;
/// Graph editor lane under the selected channel.
pub(super) const GRAPH_HEIGHT: f32 = 56.0;
/// Velocity a reset step gets, and the pan it centers on.
pub(super) const GRAPH_DEFAULT_PAN: f32 = 0.0;
/// Semitones from the root key to the top or bottom of the note lane.
pub(super) const GRAPH_NOTE_RANGE: f32 = 24.0;
/// Channel settings dialog.
pub(super) const SETTINGS_WIDTH: f32 = 320.0;
pub(super) const ROOT_KEY_CHARS: usize = 3;
/// Space between the captioned controls of the channel settings dialog.
pub(super) const SETTINGS_CONTROL_GAP: f32 = 12.0;
/// Space between a channel settings control and its caption.
pub(super) const SETTINGS_CAPTION_GAP: f32 = 2.0;
/// Caption under the mixer track display of the channel settings dialog.
pub(super) const SETTINGS_TRACK_CAPTION: &str = "Track";
/// Channel settings Misc section: cut groups, mono and portamento.
pub(super) const SETTINGS_MISC: &str = "Misc";
/// Channel settings Arp section.
pub(super) const SETTINGS_ARP: &str = "Arpeggiator";
pub(super) const SETTINGS_CUT: &str = "Cut";
pub(super) const SETTINGS_CUT_HINT: &str = "Cut group";
pub(super) const SETTINGS_CUT_BY: &str = "Cut by";
pub(super) const SETTINGS_CUT_BY_HINT: &str = "Cut by group";
/// Shown for cut group 0.
pub(super) const SETTINGS_NO_GROUP: &str = "-";
pub(super) const SETTINGS_CUT_ITSELF: &str = "Self";
pub(super) const SETTINGS_CUT_ITSELF_HINT: &str = "Cut itself";
/// Channel menu toggle for FL's Cut itself.
pub(super) const MENU_CUT_ITSELF: &str = "Cut itself";
pub(super) const SET_CUT_ITSELF: &str = "Toggle cut itself";
pub(super) const SETTINGS_MONO: &str = "Mono";
pub(super) const SETTINGS_MONO_HINT: &str = "Monophonic";
pub(super) const SETTINGS_PORTA: &str = "Porta";
pub(super) const SETTINGS_PORTA_HINT: &str = "Portamento";
pub(super) const SETTINGS_SLIDE: &str = "Slide";
pub(super) const SETTINGS_SLIDE_HINT: &str = "Glide time (ms)";
pub(super) const SETTINGS_SWING_MIX: &str = "Swing";
pub(super) const SETTINGS_SWING_MIX_HINT: &str = "Swing mix";
/// Channel settings MIDI out section: where the notes also go.
pub(super) const SETTINGS_MIDI_OUT: &str = "MIDI out";
pub(super) const SETTINGS_NOTE_TARGET: &str = "FX";
pub(super) const SETTINGS_NOTE_TARGET_HINT: &str =
    "Mixer track whose effects also get these notes (pitch corrector in MIDI mode)";
pub(super) const SETTINGS_ON: &str = "On";
pub(super) const SETTINGS_OFF: &str = "Off";
pub(super) const SETTINGS_ARP_DIRECTION: &str = "Dir";
pub(super) const SETTINGS_ARP_DIRECTION_HINT: &str = "Arpeggio direction";
pub(super) const SETTINGS_ARP_RANGE: &str = "Range";
pub(super) const SETTINGS_ARP_RANGE_HINT: &str = "Arpeggio range";
pub(super) const SETTINGS_ARP_TIME: &str = "Time";
pub(super) const SETTINGS_ARP_TIME_HINT: &str = "Arpeggio step length";
pub(super) const SETTINGS_ARP_GATE: &str = "Gate";
pub(super) const SETTINGS_ARP_GATE_HINT: &str = "Arpeggio gate";
pub(super) const SETTINGS_ARP_REPEAT: &str = "Repeat";
pub(super) const SETTINGS_ARP_REPEAT_HINT: &str = "Arpeggio repeats";
pub(super) const SETTINGS_ARP_CHORD: &str = "Chord";
pub(super) const SETTINGS_ARP_CHORD_HINT: &str = "Arpeggio chord";
pub(super) const SET_VOICE: &str = "Change channel voice";
/// Milliseconds one drag step moves the slide time.
pub(super) const SLIDE_STEP_MS: f32 = 10.0;
/// Swing mix change per drag step, as a share of 1.
pub(super) const SWING_MIX_STEP: f32 = 0.05;
/// Channel settings Time section: swing mix and time shift.
pub(super) const SETTINGS_TIME: &str = "Time";
pub(super) const SETTINGS_TIME_SHIFT: &str = "Shift";
pub(super) const SETTINGS_TIME_SHIFT_HINT: &str = "Time shift: play late, in % of a step";
/// Time shift change per drag step, as a share of a step.
pub(super) const TIME_SHIFT_STEP: f32 = 0.05;
/// Gate percent one drag step moves.
pub(super) const GATE_STEP: f32 = 0.05;
pub(super) const VOICE_CHARS: usize = 4;
/// Arpeggio directions in click order, with their labels.
pub(super) const ARP_DIRECTIONS: [(ArpDirection, &str); 6] = [
    (ArpDirection::Off, "Off"),
    (ArpDirection::Up, "Up"),
    (ArpDirection::Down, "Down"),
    (ArpDirection::UpDown, "Up-dn"),
    (ArpDirection::Sticky, "Stick"),
    (ArpDirection::Random, "Rand"),
];
/// Arpeggio chords in click order, with their labels.
pub(super) const ARP_CHORDS: [(ArpChord, &str); 6] = [
    (ArpChord::Off, "Off"),
    (ArpChord::Major, "Maj"),
    (ArpChord::Minor, "Min"),
    (ArpChord::Major7, "Maj7"),
    (ArpChord::Minor7, "Min7"),
    (ArpChord::Power, "5th"),
];
/// Arpeggio step lengths in ticks a drag walks through, with their labels.
pub(super) const ARP_TIMES: [(u32, &str); 9] = [
    (3, "1/128"),
    (6, "1/64"),
    (12, "1/32"),
    (24, "1/16"),
    (32, "1/12"),
    (48, "1/8"),
    (96, "1/4"),
    (192, "1/2"),
    (384, "1"),
];
pub(super) const SETTINGS_CHILDREN: &str = "Children";
pub(super) const SETTINGS_NO_CHILDREN: &str = "None. Select channels, then Set children.";
pub(super) const SETTINGS_SET_CHILDREN: &str = "Set children";
pub(super) const SETTINGS_SET_CHILDREN_HINT: &str = "Set layer children";
pub(super) const SET_CHILDREN: &str = "Set layer children";
pub(super) const ADD_MENU_LAYER: &str = "Layer";
pub(super) const LAYER_PREFIX: &str = "Layer";
pub(super) const MENU_EDIT_SAMPLE: &str = "Edit sample";
pub(super) const MENU_CHANNEL_SETTINGS: &str = "Channel settings...";

/// Mute LED right-click menu entries.
pub(super) const MUTE_MENU_SOLO: &str = "Solo";
pub(super) const MUTE_MENU_LOCK: &str = "Lock state";
