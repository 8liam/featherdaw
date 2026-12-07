//! Channel rack labels, controls and dimensions.

pub(super) const KEY_CONTEXT: &str = "ChannelRack";
pub(super) const ADD: &str = "+";
pub(super) const STEPS: &str = "Steps";
pub(super) const PAN: &str = "Pan";
pub(super) const VOLUME: &str = "Volume";
pub(super) const MUTE: &str = "Mute";
pub(super) const CHANNEL_PREFIX: &str = "Sampler";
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
pub(super) const NO_FREE_MIXER_TRACKS: &str = "There are too few free mixer tracks.";

pub(super) const PADDING: f32 = 6.0;
pub(super) const GAP: f32 = 4.0;
pub(super) const NAME_WIDTH: f32 = 106.0;
pub(super) const LED_SIZE: f32 = 7.0;
pub(super) const MUTE_SIZE: f32 = 13.0;
pub(super) const LED_THRESHOLD: f32 = 0.001;
pub(super) const STEP_BORDER: f32 = 1.0;
pub(super) const STEP_GAP: f32 = 2.0;
pub(super) const MINI_NOTE_HEIGHT: f32 = 2.0;
pub(super) const MIDI_MAX: u8 = 127;
pub(super) const STEP_VELOCITY: f32 = 1.0;
