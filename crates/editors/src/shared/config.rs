//! Shared editor metrics and labels.

use studio_core::Snap;

use super::types::ToolbarPlacement;

pub(super) const INITIAL_SCALE: f64 = 0.9;
/// Pixels per tick of a new playlist: 23 px per bar, with a number on every
/// second one.
pub(super) const PLAYLIST_INITIAL_SCALE: f64 = 0.06;
/// Pixels per tick of a new piano roll: 400 px per bar.
pub(super) const PIANO_INITIAL_SCALE: f64 = 1.04;
pub(super) const MIN_SCALE: f64 = 0.00001;
pub(super) const MAX_SCALE: f64 = 20.0;
pub(super) const MIN_GRID_PX: f64 = 9.0;
/// Narrowest gap between ruler bar numbers; closer bars skip labels, as FL
/// thins its ruler when zoomed out.
pub(super) const MIN_BAR_LABEL_PX: f64 = 28.0;
pub(super) const MAX_ZOOM_SLOTS: [f64; 3] = [0.25, 0.9, 2.4];
pub(super) const ZOOM_FACTOR: f64 = 1.4;
pub(super) const WHEEL_ZOOM_GAIN: f64 = 0.009;
pub(super) const WHEEL_LINE: f32 = 24.0;
/// Width of the resize handle at the end of a note or clip.
pub(super) const RESIZE_HANDLE: f32 = 8.0;
/// Largest share of a narrow item's width its end handle takes.
pub(super) const RESIZE_END_SHARE: f32 = 0.4;
/// Width of the resize handle at the start of a note or clip.
pub(super) const RESIZE_START_HANDLE: f32 = 6.0;
/// Narrowest item with a start handle. A clip of one bar has it at the
/// starting zoom.
pub(super) const RESIZE_START_MIN_WIDTH: f32 = 20.0;
/// Pixels between the points where a delete or mute drag looks for items.
pub(super) const BRUSH_STEP: f32 = 5.0;
pub(super) const DRAG_THRESHOLD: f32 = 3.0;
pub(crate) const LINE: f32 = 1.0;
pub(super) const LABEL_INSET: f32 = 5.0;
pub(super) const LABEL_SIZE: f32 = 11.0;
/// Narrowest space in a caption that shows the clip's title.
pub(super) const MIN_TITLE_WIDTH: f32 = 8.0;
pub(super) const ITEM_MIN_WIDTH: f32 = 2.0;
pub(super) const TOOLBAR_HEIGHT: f32 = 24.0;
pub(super) const TOOL_GAP: f32 = 2.0;
/// Where each editor shows its toolbar. The workspace mounts
/// `header_controls()` in the panel title bar, so the in-editor row is off.
pub const TOOLBAR_PLACEMENT: ToolbarPlacement = ToolbarPlacement::PanelHeader;
/// Side of a glyph menu button, matching the title bar tools of the theme.
pub(super) const GLYPH_BUTTON_SIZE: f32 = 20.0;
/// Glyph inside a menu button, matching the flat tool button glyph.
pub(super) const GLYPH_SIZE: f32 = 16.0;
/// Spacer between tool groups in the header. With the `TOOL_GAP` on both of
/// its sides, groups are 8 px apart.
pub(super) const GROUP_GAP: f32 = 4.0;
pub(super) const HEADER_TEXT_SIZE: f32 = 12.0;
pub(super) const MENU_BUTTON_ID: &str = "editor-menu";
pub(super) const WRENCH_BUTTON_ID: &str = "editor-wrench";
pub(super) const SNAP_BUTTON_ID: &str = "editor-snap";
pub(super) const SCALE_BUTTON_ID: &str = "editor-scale";
pub(super) const CHORD_BUTTON_ID: &str = "editor-chord";
pub(super) const TITLE_BUTTON_ID: &str = "editor-title";
pub(super) const PIANO_MENU_TIP: &str = "Piano roll menu";
pub(super) const PLAYLIST_MENU_TIP: &str = "Playlist menu";
pub(super) const WRENCH_TIP: &str = "Note tools";
pub(super) const SNAP_TIP: &str = "Snap to grid";
pub(super) const SCALE_TIP: &str = "Snap to scale";
pub(super) const CHORD_TIP: &str = "Chord stamp";
pub(super) const CHANNEL_TIP: &str = "Target channel";
pub(super) const CHANNEL_WHEEL_ID: &str = "editor-title-wheel";
/// Pixels of wheel travel per line when stepping the target channel.
pub(super) const CHANNEL_WHEEL_LINE: f32 = 24.0;
pub(super) const PIANO_TITLE: &str = "Piano roll";
pub(super) const PLAYLIST_TITLE: &str = "Playlist - Arrangement";
pub(super) const TITLE_SEPARATOR: &str = " - ";
pub(super) const NOTES_SUBMENU: &str = "Notes";
pub(super) const SCALE_SUBMENU: &str = "Scale";
pub(super) const CHORD_SUBMENU: &str = "Chord";
pub(super) const SNAP_SUBMENU: &str = "Snap";
pub(super) const GHOSTS_ITEM: &str = "Ghost notes";
pub(super) const GHOST_CHANNELS_SUBMENU: &str = "Ghost channels";
pub(super) const VELOCITY_ITEM: &str = "Velocity lane";
pub(super) const TIME_RULER_ITEM: &str = "Show time in ruler";
pub(super) const SHOW_ALL_ITEM: &str = "Show all";
/// Snap choices of the magnet menu, in FL order.
pub(super) const SNAP_CHOICES: [(Snap, &str); 7] = [
    (Snap::Line, "Line"),
    (Snap::QuarterStep, "1/4 step"),
    (Snap::HalfStep, "1/2 step"),
    (Snap::Step, "Step"),
    (Snap::Beat, "Beat"),
    (Snap::Bar, "Bar"),
    (Snap::None, "None"),
];
pub(super) const VELOCITY_DEFAULT: f32 = 0.78;
pub(super) const VELOCITY_WHEEL: f32 = 0.035;
pub(super) const MAX_KEY: u8 = 127;
pub(crate) const PATTERN_PICKER_WIDTH: f32 = 162.0;
/// Space between the picker and the track headers.
pub(crate) const PATTERN_PICKER_GAP: f32 = 7.0;
pub(super) const PIANO_ROW_HEIGHT: f32 = 19.0;
/// Gap between a note and the lines of its row.
pub(super) const NOTE_ROW_GAP: f32 = 1.0;
/// Event lane of a new piano roll.
pub(super) const VELOCITY_LANE_HEIGHT: f32 = 186.0;
/// Lowest event lane the divider leaves: its target button still fits.
pub(super) const VELOCITY_LANE_MIN: f32 = 32.0;
/// Largest share of the space under the ruler the event lane takes.
pub(super) const VELOCITY_LANE_SHARE: f32 = 1.0 / 3.0;
/// Height of the divider between the notes and the event lane.
pub(super) const LANE_DIVIDER_HEIGHT: f32 = 8.0;
/// Dots of the divider's grip, their side and the distance between them.
pub(super) const GRIP_DOTS: usize = 5;
pub(super) const GRIP_DOT_SIZE: f32 = 2.0;
pub(super) const GRIP_DOT_PITCH: f32 = 4.0;
/// Space around the piano roll inside its panel. The scrollbar is in the
/// right margin.
pub(super) const PIANO_MARGIN_LEFT: f32 = 4.0;
pub(super) const PIANO_MARGIN_RIGHT: f32 = 29.0;
pub(super) const PIANO_MARGIN_BOTTOM: f32 = 5.0;
/// Width of the piano roll's scrollbar and its gap to the notes.
pub(super) const SCROLLBAR_WIDTH: f32 = 16.0;
pub(super) const SCROLLBAR_GAP: f32 = 5.0;
/// Space between the thumb and the edges of the scrollbar.
pub(super) const SCROLLBAR_THUMB_INSET: f32 = 4.0;
/// Shortest scrollbar thumb.
pub(super) const SCROLLBAR_MIN_THUMB: f32 = 24.0;
/// Lane of the marker names under the playlist ruler, and its gap to the
/// first track.
pub(super) const MARKER_LANE_HEIGHT: f32 = 16.0;
pub(super) const MARKER_LANE_GAP: f32 = 2.0;
/// Space between a track's chip and the clips.
pub(super) const TRACK_CHIP_GUTTER: f32 = 12.0;
/// Space under a chip and under a clip, up to the next track.
pub(super) const TRACK_GAP: f32 = 3.0;
pub(super) const TRACK_CHIP_CORNER: f32 = 3.0;
/// Color bar at the left edge of a track chip.
pub(super) const TRACK_BAR_WIDTH: f32 = 2.0;
/// Space between the color bar and what follows it.
pub(super) const TRACK_NAME_INSET: f32 = 2.0;
/// Part at the right end of a track chip that switches its mute.
pub(super) const TRACK_MUTE_WIDTH: f32 = 24.0;
/// Left edge of the "+" over the track chips.
pub(super) const INSERT_TRACK_INSET: f32 = 4.0;
pub(super) const INSERT_TRACK_BUTTON_ID: &str = "playlist-insert-track";
/// Name indent of a track grouped with the one above.
pub(super) const TRACK_GROUP_INDENT: f32 = 10.0;
/// Side of a track header icon, and its gap from the top and the name.
pub(super) const TRACK_ICON_SIZE: f32 = 12.0;
pub(super) const TRACK_ICON_INSET: f32 = 3.0;
/// Height of the name strip at the top of a track header.
pub(super) const TRACK_NAME_HEIGHT: f32 = 16.0;
/// Side of the mute LED at the bottom right of a track header.
pub(super) const TRACK_LED_SIZE: f32 = 6.0;
/// Inset of the mute LED from the chip's bottom right corner.
pub(super) const TRACK_LED_INSET: f32 = 6.0;
/// Opacity of the track color over the header.
pub(super) const TRACK_TINT_ALPHA: f32 = 0.12;
/// Width of the black keys as a share of the keyboard.
pub(super) const BLACK_KEY_SHARE: f32 = 0.64;
/// Opacity of the shade after the pattern end.
pub(super) const PATTERN_END_ALPHA: f32 = 0.28;
/// Width of the play position triangle on the ruler.
pub(super) const PLAY_MARKER_WIDTH: f32 = 9.0;
/// Height of the play position triangle on the ruler.
pub(super) const PLAY_MARKER_HEIGHT: f32 = 7.0;

pub(super) const PLAYHEAD_FOLLOW_INSET: f64 = 0.2;
/// Piano roll rows assumed visible when revealing a key before the first layout.
pub(super) const REVEAL_FALLBACK_ROWS: f32 = 18.0;
pub(super) const PLAYHEAD_FOLLOW_EDGE: f64 = 0.9;
pub(super) const DRAW: &str = "Draw";
pub(super) const PAINT: &str = "Paint";
pub(super) const DELETE: &str = "Delete";
pub(super) const SELECT: &str = "Select";
pub(super) const SLICE: &str = "Slice";
pub(super) const MUTE: &str = "Mute";
pub(super) const SOLO: &str = "Solo track";
pub(super) const LOCK_MUTE: &str = "Lock mute";
pub(super) const ZOOM: &str = "Zoom";
pub(super) const ADD_NOTES: &str = "Draw notes";
pub(super) const ADD_CLIPS: &str = "Draw clips";
pub(super) const MOVE: &str = "Move selection";
pub(super) const CLONE: &str = "Clone selection";
pub(super) const RESIZE: &str = "Resize selection";
pub(super) const QUANTIZE: &str = "Quantize notes";
pub(super) const LEGATO: &str = "Legato";
pub(super) const PASTE: &str = "Paste";
pub(super) const DUPLICATE: &str = "Duplicate selection";
pub(super) const DROP_AUDIO: &str = "Place audio clip";
pub(super) const DROP_PATTERN: &str = "Place pattern clip";
pub(super) const PROPERTIES: &str = "Note properties";
pub(super) const PATTERN_PROPERTIES: &str = "Pattern source properties";
pub(super) const AUDIO_PROPERTIES: &str = "Audio source properties";
pub(super) const SAVE: &str = "Apply";
pub(super) const CANCEL: &str = "Cancel";
pub(super) const NAME: &str = "Name";
pub(super) const COLOR: &str = "Color";
pub(super) const INVALID_PROPERTIES: &str = "Enter a valid value for each field.";
pub(super) const PROPERTIES_WIDTH: f32 = 220.0;
pub(super) const PROPERTIES_HEIGHT: f32 = 360.0;
