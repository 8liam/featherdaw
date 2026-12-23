//! Mixer labels and layout constants.

pub(crate) const KEY_CONTEXT: &str = "Mixer";
pub(crate) const BINDING_CONTEXT: &str = "Mixer && !Input";

// Strip, top to bottom: number cell, name, phase, swap and FX switches,
// recording switches, pan and separation, mute LED, fader with the peak meter
// beside it, readout, send switch.
pub(crate) const STRIP_WIDTH: f32 = 56.0;
/// Strip width presets of the mixer menu: label and width. The normal
/// width is `STRIP_WIDTH`; wide gives long names room, narrow fits more
/// tracks in a docked mixer.
pub(crate) const STRIP_WIDTHS: [(&str, f32); 3] = [
    ("Narrow strips", 52.0),
    ("Normal strips", STRIP_WIDTH),
    ("Wide strips", 72.0),
];
pub(crate) const NUMBER_HEIGHT: f32 = 16.0;
pub(crate) const NAME_HEIGHT: f32 = 18.0;
/// Line at the right edge of a strip.
pub(crate) const STRIP_BORDER: f32 = 1.0;
/// Space between the groups of a strip.
pub(crate) const GROUP_GAP: f32 = 2.0;
/// Top of the fader, below everything else but the readout and the send switch.
pub(crate) const FADER_TOP: f32 = NUMBER_HEIGHT
    + NAME_HEIGHT
    + TOOLS_ROW_HEIGHT * 2.0
    + PAN_ROW_HEIGHT
    + LED_ROW_HEIGHT
    + GROUP_GAP * 4.0;
/// Space between the fader and the peak meter.
pub(crate) const METER_GAP: f32 = 6.0;
/// Row of the phase, swap and FX master switches, and of the recording ones.
pub(crate) const TOOLS_ROW_HEIGHT: f32 = 16.0;
pub(crate) const TOOL_SIZE: f32 = 13.0;
pub(crate) const TOOL_GAP: f32 = 2.0;
/// The four recording switches, small enough for a narrow strip.
pub(crate) const RECORD_SIZE: f32 = 12.0;
pub(crate) const RECORD_GAP: f32 = 1.0;
pub(crate) const TOOL_GLYPH_SIZE: f32 = 9.0;
pub(crate) const LED_ROW_HEIGHT: f32 = 14.0;
pub(crate) const MUTE_SIZE: f32 = 10.0;
pub(crate) const SOLO_RING: f32 = 2.0;
pub(crate) const PAN_ROW_HEIGHT: f32 = 20.0;
pub(crate) const PAN_GAP: f32 = 6.0;
pub(crate) const READOUT_HEIGHT: f32 = 14.0;
pub(crate) const SEND_ROW_HEIGHT: f32 = 18.0;
pub(crate) const SEND_SIZE: f32 = 14.0;
pub(crate) const SEND_CORNER: f32 = 2.0;
/// Gap between the send switch edge and its painted arrowhead.
pub(crate) const SEND_ARROW_INSET: f32 = 3.5;
/// Opacity of a send switch that cannot be used.
pub(crate) const BLOCKED_OPACITY: f32 = 0.3;
/// Space between the clip light and the top of the meter.
pub(crate) const CLIP_GAP: f32 = 2.0;
/// Height of the clip light, matching `studio_ui::ClipIndicator`.
pub(crate) const CLIP_HEIGHT: f32 = 6.0;
/// Peaks at or above full scale light the clip indicator.
pub(crate) const CLIP_LEVEL: f32 = 1.0;
/// Width of the gap between the master and current dock and the inserts.
pub(crate) const DOCK_GAP: f32 = 4.0;
pub(crate) const ROUTE_MENU_HEIGHT: f32 = 320.0;
/// Smallest fader height change, in pixels, that refits the strips.
pub(crate) const STRETCH_EPSILON: f32 = 0.5;

pub(crate) const MASTER_CELL: &str = "M";
pub(crate) const CURRENT_CELL: &str = "C";
pub(crate) const UNMUTED_HINT: &str = "Mute track";
pub(crate) const MUTED_HINT: &str = "Unmute track";
pub(crate) const SOLOED_HINT: &str = "End solo";
pub(crate) const PHASE_GLYPH: &str = "Ø";
pub(crate) const SWAP_GLYPH: &str = "⇄";
pub(crate) const PHASE_HINT: &str = "Invert phase";
pub(crate) const PHASE_ON_HINT: &str = "Restore phase";
pub(crate) const SWAP_HINT: &str = "Swap left and right";
pub(crate) const SWAP_ON_HINT: &str = "Restore left and right";
pub(crate) const ARM_GLYPH: &str = "R";
pub(crate) const ARM_HINT: &str = "Arm for recording";
pub(crate) const ARM_ON_HINT: &str = "Disarm recording";
/// Stereo input pairs the input switch steps through.
pub(crate) const INPUT_PAIRS: u8 = 8;
pub(crate) const INPUT_NONE_GLYPH: &str = "-";
pub(crate) const INPUT_HINT: &str = "Recording input";
pub(crate) const MONITOR_GLYPH: &str = "M";
pub(crate) const MONITOR_AUTO_GLYPH: &str = "A";
pub(crate) const MONITOR_OFF_HINT: &str = "Monitoring off";
pub(crate) const MONITOR_ON_HINT: &str = "Monitoring on";
pub(crate) const MONITOR_AUTO_HINT: &str = "Monitor while armed";
pub(crate) const RECORD_WET_GLYPH: &str = "W";
pub(crate) const RECORD_DRY_HINT: &str = "Recording dry: effects stay live. Click to print them";
pub(crate) const RECORD_WET_HINT: &str = "Printing effects into takes. Click to record dry";
pub(crate) const FX_ON_HINT: &str = "Bypass effects";
pub(crate) const FX_BYPASSED_HINT: &str = "Enable effects";
pub(crate) const SEPARATION_LABEL: &str = "Stereo separation";
/// Scales a -1 to 1 value to a percentage readout.
pub(crate) const PERCENT: f32 = 100.0;
pub(crate) const UNMUTE_ALL_LABEL: &str = "Unmute all tracks";
pub(crate) const SEND_HINT: &str = "Send selected track here";
pub(crate) const SENDING_HINT: &str = "Remove send";
pub(crate) const SEND_BLOCKED_HINT: &str = "A send here would make a loop.";
pub(crate) const SIDECHAIN_HINT: &str = "Remove sidechain";
/// FL's send menu item that turns a send into a sidechain-only send.
pub(crate) const SIDECHAIN_LABEL: &str = "Sidechain to this track";
/// Marks a sidechain send in the send list.
pub(crate) const SIDECHAIN_TAG: &str = "SC";
pub(crate) const PAN_LABEL: &str = "Pan";
pub(crate) const NAME_HINT: &str = "Track name";
pub(crate) const RENAME_LABEL: &str = "Rename";
pub(crate) const RESAMPLE_LABEL: &str = "Resample to audio";
pub(crate) const RESAMPLE_REPLACE_LABEL: &str = "Replace with audio";
pub(crate) const COLOR_LABEL: &str = "Color";
pub(crate) const ICON_LABEL: &str = "Icon";
pub(crate) const NAME_ICON_SIZE: f32 = 9.0;
/// Track color presets for the name menu: label and `0xRRGGBB` value.
pub(crate) const TRACK_COLORS: [(&str, u32); 8] = [
    ("Slate", 0x485056),
    ("Red", 0xC0504D),
    ("Orange", 0xD9822B),
    ("Yellow", 0xC9B03A),
    ("Green", 0x5E9E4A),
    ("Teal", 0x3E9A93),
    ("Blue", 0x4A78B5),
    ("Purple", 0x8A5BB0),
];
pub(crate) const MOVE_LABEL: &str = "Move mixer track";
pub(crate) const LINK_LABEL: &str = "Route selected channels";

// Title bar header.
pub(crate) const MIXER_TITLE: &str = "Mixer";
pub(crate) const TITLE_SEPARATOR: &str = " - ";
pub(crate) const MIXER_MENU: &str = "Mixer menu";
pub(crate) const MENU_RENAME: &str = "Rename track";
pub(crate) const MENU_SOLO: &str = "Solo track";
pub(crate) const MENU_LINK: &str = "Route selected channels to this track";
pub(crate) const MENU_MOVE_LEFT: &str = "Move track left";
pub(crate) const MENU_MOVE_RIGHT: &str = "Move track right";
pub(crate) const MENU_SELECT_ALL: &str = "Select all tracks";
pub(crate) const MENU_UNMUTE_ALL: &str = UNMUTE_ALL_LABEL;
pub(crate) const MENU_INSPECTOR: &str = "Show track inspector";
pub(crate) const INSPECTOR_HINT: &str = "Show or hide the track inspector";
pub(crate) const HEADER_GLYPH_SIZE: f32 = 11.0;
pub(crate) const INSPECTOR_GLYPH_SIZE: f32 = 14.0;
pub(crate) const HEADER_GAP: f32 = 5.0;

// Track inspector.
pub(crate) const EFFECTS_WIDTH: f32 = 210.0;
pub(crate) const SLOT_HEIGHT: f32 = 22.0;
/// Space between two slots.
pub(crate) const SLOT_GAP: f32 = 2.0;
/// Space between the controls of a slot.
pub(crate) const SLOT_CONTROL_GAP: f32 = 4.0;
pub(crate) const SLOT_LED_SIZE: f32 = 8.0;
pub(crate) const SLOT_MENU_SIZE: f32 = 16.0;
pub(crate) const SLOT_GLYPH_SIZE: f32 = 9.0;
/// Opacity of a bypassed effect name.
pub(crate) const BYPASSED_OPACITY: f32 = 0.45;
pub(crate) const OUTPUT_HEIGHT: f32 = 24.0;
/// Headings and rows of the sends and inputs.
pub(crate) const LIST_ROW_HEIGHT: f32 = 20.0;
pub(crate) const SLOT_PREFIX: &str = "Slot";
pub(crate) const SLOT_MENU: &str = "Slot menu";
pub(crate) const OPEN_EDITOR_LABEL: &str = "Open editor";
pub(crate) const BYPASSED_HINT: &str = "Enable effect";
pub(crate) const ENABLED_HINT: &str = "Bypass effect";
pub(crate) const OUTPUT_LABEL: &str = "Output";
pub(crate) const MASTER_OUTPUT: &str = "Master output";
pub(crate) const ROUTE_HINT: &str = "Route track";
pub(crate) const ROUTE_PREFIX: &str = "To";
pub(crate) const VOLUME_LABEL: &str = "Volume";
pub(crate) const PEAK_LABEL: &str = "Peak";
pub(crate) const RMS_LABEL: &str = "RMS";
pub(crate) const LUFS_LABEL: &str = "Loudness";
pub(crate) const LUFS_UNIT: &str = "LUFS";
/// Shown for loudness under the gate or before 400 ms have played.
pub(crate) const LUFS_SILENT: &str = "-inf LUFS";
pub(crate) const LUFS_TITLE: &str = "Master loudness";
pub(crate) const LUFS_HINT: &str = "Momentary loudness of the master output (400 ms)";
/// Height of the loudness row above the inspector.
pub(crate) const LUFS_ROW_HEIGHT: f32 = 20.0;
pub(crate) const METER_RESET_HINT: &str = "Click to reset peak and clip";

/// Momentary loudness for display, one decimal.
pub(crate) fn format_lufs(lufs: Option<f32>) -> String {
    lufs.map_or_else(
        || LUFS_SILENT.to_owned(),
        |lufs| format!("{lufs:.1} {LUFS_UNIT}"),
    )
}
pub(crate) const MIX_LABEL: &str = "Mix";
pub(crate) const DRAG_SLOT_HINT: &str = "Drag to reorder";
pub(crate) const MOVE_UP_LABEL: &str = "Move up";
pub(crate) const MOVE_DOWN_LABEL: &str = "Move down";
pub(crate) const REMOVE_EFFECT_LABEL: &str = "Remove effect";
pub(crate) const REPLACE_EFFECT_LABEL: &str = "Replace";
pub(crate) const RENAME_EFFECT_LABEL: &str = "Rename";
pub(crate) const RESET_EFFECT_NAME_LABEL: &str = "Reset name";

pub(crate) const SENDS_TITLE: &str = "Sends";
pub(crate) const NO_SENDS_LABEL: &str = "No sends";
pub(crate) const ADD_SEND_LABEL: &str = "Add send";
pub(crate) const REMOVE_SEND_LABEL: &str = "Remove send";
pub(crate) const SEND_LEVEL_LABEL: &str = "Send level";
pub(crate) const SEND_GLYPH_SIZE: f32 = 10.0;

// What feeds the selected track.
pub(crate) const INPUTS_TITLE: &str = "Inputs";
pub(crate) const NO_INPUTS_LABEL: &str = "Nothing feeds this track";
pub(crate) const ROUTE_HERE_LABEL: &str = "Route a track here";
pub(crate) const INPUT_HINT_SELECT: &str = "Select this track";
/// Tags of the ways a track can feed another.
pub(crate) const INPUT_ROUTE_TAG: &str = "Out";
pub(crate) const INPUT_SEND_TAG: &str = "Send";

/// Strip opacity while a browser sample is dragged over it.
pub(crate) const DROP_OPACITY: f32 = 0.6;
