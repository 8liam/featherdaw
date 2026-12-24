//! Theme types.

use gpui::{Global, Hsla, Pixels};
use studio_core::ThemeChoice;

/// All tokens used by components.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// Colors.
    pub colors: ThemeColors,
    /// Sizes.
    pub sizes: ThemeSizes,
}

impl Global for Theme {}

/// What the user picked and the theme it shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeStatus {
    /// The user's pick.
    pub choice: ThemeChoice,
    /// The theme on screen. Never `System`.
    pub shown: ThemeChoice,
}

impl Global for ThemeStatus {}

/// Color tokens.
#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    /// Window background.
    pub background: Hsla,
    /// Panel body.
    pub panel: Hsla,
    /// Panel title bar and toolbar.
    pub panel_header: Hsla,
    /// Floating panel title bar.
    pub title_bar: Hsla,
    /// Borders and dividers.
    pub border: Hsla,
    /// Hovered rows, menu items and buttons.
    pub hover: Hsla,
    /// Main text.
    pub text: Hsla,
    /// Secondary text.
    pub text_muted: Hsla,
    /// Orange accent.
    pub accent: Hsla,
    /// Hovered accent face.
    pub accent_hover: Hsla,
    /// Pressed accent face.
    pub accent_active: Hsla,
    /// Dark glyph drawn on an orange face.
    pub accent_ink: Hsla,
    /// Tool button face.
    pub tool_face: Hsla,
    /// Light top edge of a tool button face.
    pub tool_bevel: Hsla,
    /// Glyph of the active flat tool.
    pub tool_active_glyph: Hsla,
    /// Tinted fill of an active control, under `tool_active_glyph`.
    pub active: Hsla,
    /// Fill of a selected row.
    pub selected: Hsla,
    /// Lit step.
    pub step_on: Hsla,
    /// Lit step in every other group of four.
    pub step_on_alt: Hsla,
    /// Unlit step.
    pub step_off: Hsla,
    /// Unlit step in every other group of four.
    pub step_off_alt: Hsla,
    /// Bar lines.
    pub grid_bar: Hsla,
    /// Beat lines.
    pub grid_beat: Hsla,
    /// Step lines.
    pub grid_step: Hsla,
    /// Piano roll grid row.
    pub grid_row: Hsla,
    /// Piano roll grid row on a black key.
    pub grid_row_alt: Hsla,
    /// Timeline ruler background.
    pub ruler: Hsla,
    /// Piano roll note.
    pub note: Hsla,
    /// Selected note.
    pub note_selected: Hsla,
    /// Pattern clip.
    pub clip_pattern: Hsla,
    /// Audio clip.
    pub clip_audio: Hsla,
    /// Names, miniature notes and waveforms drawn on a clip.
    pub clip_ink: Hsla,
    /// The opposite of `clip_ink`, for project colors it cannot be read on.
    /// `ThemeColors::ink_on` picks between the two.
    pub clip_ink_inverse: Hsla,
    /// Selection rectangle, drawn translucent.
    pub selection: Hsla,
    /// Red time range tint over the ruler and clips, drawn translucent.
    pub timeline_selection: Hsla,
    /// Playhead line and play marker.
    pub playhead: Hsla,
    /// Meter below the warning zone.
    pub meter_low: Hsla,
    /// Meter warning zone.
    pub meter_mid: Hsla,
    /// Meter clip zone.
    pub meter_high: Hsla,
    /// Muted items.
    pub muted: Hsla,
    /// Lit LED, such as an unmuted channel.
    pub led_on: Hsla,
    /// Unlit LED.
    pub led_off: Hsla,
    /// Fader cap.
    pub fader_cap: Hsla,
    /// Fader cap of the selected track.
    pub fader_cap_selected: Hsla,
    /// Record button and armed states.
    pub record: Hsla,
    /// LCD face.
    pub lcd_face: Hsla,
    /// LCD digits.
    pub lcd_digit: Hsla,
    /// Pale entry field, such as the pattern selector.
    pub pale_field: Hsla,
    /// Text on a pale field.
    pub pale_field_ink: Hsla,
    /// White keys of the piano roll keyboard.
    pub white_key: Hsla,
    /// Black keys of the piano roll keyboard and the labels on white keys.
    pub black_key: Hsla,
    /// Finished work and other good news.
    pub success: Hsla,
    /// Aqua and navy, for an editor whose look they are part of.
    pub aqua: AccentColors,
    /// Line around the control that holds the keyboard focus. The accent,
    /// made legible on every surface a control sits on.
    pub focus: Hsla,
}

/// A second accent a theme offers, for [`ThemeColors::with_accent`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccentColors {
    /// The accent.
    pub accent: Hsla,
    /// Hovered accent face.
    pub hover: Hsla,
    /// Pressed accent face.
    pub active: Hsla,
    /// Glyph drawn on an accent face.
    pub ink: Hsla,
    /// Lends its hue and saturation to the surfaces, which keep the
    /// theme's lightness.
    pub tint: Hsla,
}

/// Size tokens.
#[derive(Debug, Clone, Copy)]
pub struct ThemeSizes {
    /// Toolbar.
    pub toolbar_height: Pixels,
    /// Hint bar.
    pub hint_bar_height: Pixels,
    /// Browser tree row.
    pub browser_row_height: Pixels,
    /// Channel rack row.
    pub channel_row_height: Pixels,
    /// Small knob diameter.
    pub knob_small: Pixels,
    /// Large knob diameter.
    pub knob_large: Pixels,
    /// Fader track width.
    pub fader_width: Pixels,
    /// Fader height.
    pub fader_height: Pixels,
    /// Meter thickness.
    pub meter_width: Pixels,
    /// Title bar height of a floating panel.
    pub panel_title_height: Pixels,
    /// Title bar height of a docked view, such as the playlist.
    pub docked_title_height: Pixels,
    /// Side of a tool button in a title bar.
    pub title_tool: Pixels,
    /// Step button width.
    pub step_width: Pixels,
    /// Step button height.
    pub step_height: Pixels,
    /// Piano roll keyboard column.
    pub piano_key_width: Pixels,
    /// Timeline ruler.
    pub ruler_height: Pixels,
    /// Playlist track header.
    pub track_header_width: Pixels,
    /// Small playlist track.
    pub track_height_small: Pixels,
    /// Normal playlist track.
    pub track_height_normal: Pixels,
    /// Large playlist track.
    pub track_height_large: Pixels,
}

/// [`AccentColors`] as `0xrrggbb`.
#[derive(Debug, Clone, Copy)]
pub(super) struct AccentPalette {
    pub(super) accent: u32,
    pub(super) hover: u32,
    pub(super) active: u32,
    pub(super) ink: u32,
    pub(super) tint: u32,
}

/// The colors of one theme as `0xrrggbb`. Fields match `ThemeColors`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Palette {
    /// Dark text on light surfaces.
    pub(super) light: bool,
    pub(super) background: u32,
    pub(super) panel: u32,
    pub(super) panel_header: u32,
    pub(super) title_bar: u32,
    pub(super) border: u32,
    pub(super) hover: u32,
    pub(super) text: u32,
    pub(super) text_muted: u32,
    pub(super) accent: u32,
    pub(super) accent_hover: u32,
    pub(super) accent_active: u32,
    pub(super) accent_ink: u32,
    pub(super) tool_face: u32,
    pub(super) tool_bevel: u32,
    pub(super) tool_active_glyph: u32,
    pub(super) active: u32,
    pub(super) selected: u32,
    pub(super) step_on: u32,
    pub(super) step_on_alt: u32,
    pub(super) step_off: u32,
    pub(super) step_off_alt: u32,
    pub(super) grid_bar: u32,
    pub(super) grid_beat: u32,
    pub(super) grid_step: u32,
    pub(super) grid_row: u32,
    pub(super) grid_row_alt: u32,
    pub(super) ruler: u32,
    pub(super) note: u32,
    pub(super) note_selected: u32,
    pub(super) clip_pattern: u32,
    pub(super) clip_audio: u32,
    pub(super) clip_ink: u32,
    pub(super) clip_ink_inverse: u32,
    pub(super) selection: u32,
    pub(super) timeline_selection: u32,
    pub(super) playhead: u32,
    pub(super) meter_low: u32,
    pub(super) meter_mid: u32,
    pub(super) meter_high: u32,
    pub(super) muted: u32,
    pub(super) led_on: u32,
    pub(super) led_off: u32,
    pub(super) fader_cap: u32,
    pub(super) fader_cap_selected: u32,
    pub(super) record: u32,
    pub(super) lcd_face: u32,
    pub(super) lcd_digit: u32,
    pub(super) pale_field: u32,
    pub(super) pale_field_ink: u32,
    pub(super) white_key: u32,
    pub(super) black_key: u32,
    pub(super) success: u32,
    pub(super) aqua: AccentPalette,
}
