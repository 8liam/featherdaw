//! Channel rack labels, controls and dimensions.

pub(super) const KEY_CONTEXT: &str = "ChannelRack";
pub(super) const ADD: &str = "+";
pub(super) const PATTERN_LENGTH: &str = "Pattern length in steps. Drag to change.";
pub(super) const PAN: &str = "Pan";
pub(super) const VOLUME: &str = "Volume";
pub(super) const UNMUTED_HINT: &str = "On. Click to mute, right-click to solo.";
pub(super) const MUTED_HINT: &str = "Muted. Click to unmute, right-click to solo.";
pub(super) const SOLOED_HINT: &str = "Solo. Right-click to restore the other channels.";
pub(super) const MIXER_TRACK: &str = "Mixer track";
pub(super) const ROUTE_HINT: &str = "Drag to change.";
pub(super) const CHANNEL_PREFIX: &str = "Sampler";
pub(super) const ADD_CHANNEL: &str = "Add channel";
pub(super) const ADD_MENU_SAMPLER: &str = "Sampler";
pub(super) const EDIT_INSTRUMENT: &str = "Edit instrument";
pub(super) const CLONE_SUFFIX: &str = " copy";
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
/// Channel button: FL's channel operations menu holds rename and the piano roll.
pub(super) const NAME_HINT: &str = "Click to select, right-click for the channel menu.";
pub(super) const MENU_PIANO_ROLL: &str = "Piano roll";
pub(super) const MENU_RENAME: &str = "Rename...";
pub(super) const SELECT_HINT: &str = "Click to select, right-click to toggle in the selection.";
pub(super) const CHANNEL_OPTIONS: &str = "Channel options";
pub(super) const DISPLAY_FILTER: &str = "Display filter";
pub(super) const FILTER_ALL: &str = "All";
pub(super) const MENU_ADD_SAMPLER: &str = "Add sampler channel";
pub(super) const MENU_CLONE: &str = "Clone selected";
pub(super) const MENU_DELETE: &str = "Delete selected";
pub(super) const MENU_MOVE_UP: &str = "Move selected up";
pub(super) const MENU_MOVE_DOWN: &str = "Move selected down";
pub(super) const MENU_ROUTE: &str = "Assign selected to free mixer tracks";
pub(super) const MENU_COPY: &str = "Copy steps";
pub(super) const MENU_CUT: &str = "Cut steps";
pub(super) const MENU_PASTE: &str = "Paste steps";
pub(super) const MENU_SHIFT_LEFT: &str = "Shift steps left";
pub(super) const MENU_SHIFT_RIGHT: &str = "Shift steps right";
pub(super) const NO_FREE_MIXER_TRACKS: &str = "There are too few free mixer tracks.";

pub(super) const PADDING: f32 = 6.0;
pub(super) const GAP: f32 = 4.0;
pub(super) const NAME_WIDTH: f32 = 106.0;
pub(super) const NAME_HEIGHT: f32 = 22.0;
pub(super) const NAME_CORNER: f32 = 3.0;
pub(super) const TYPE_GLYPH_SIZE: f32 = 11.0;
pub(super) const MUTE_SIZE: f32 = 10.0;
/// Channel selector: a thin upright pill right of the name.
pub(super) const SELECT_WIDTH: f32 = 7.0;
pub(super) const SELECT_HEIGHT: f32 = 22.0;
pub(super) const SELECT_CORNER: f32 = 3.0;
pub(super) const SELECT_INSET: f32 = 2.0;
pub(super) const SOLO_RING: f32 = 2.0;
pub(super) const MUTED_OPACITY: f32 = 0.5;
pub(super) const LED_THRESHOLD: f32 = 0.001;
pub(super) const STEP_BORDER: f32 = 1.0;
pub(super) const STEP_GAP: f32 = 2.0;
/// Pads alternate grey-blue and red-brown in groups of this many, as in FL.
pub(super) const STEP_GROUP: u32 = 4;
pub(super) const MINI_NOTE_HEIGHT: f32 = 4.0;
pub(super) const MIDI_MAX: u8 = 127;
pub(super) const STEP_VELOCITY: f32 = 1.0;

/// Title bar header controls; they must fit the 20 px bar.
pub(super) const HEADER_GAP: f32 = 4.0;
pub(super) const HEADER_BUTTON_SIZE: f32 = 18.0;
pub(super) const HEADER_GLYPH_SIZE: f32 = 11.0;
pub(super) const LENGTH_CHARS: usize = 3;
