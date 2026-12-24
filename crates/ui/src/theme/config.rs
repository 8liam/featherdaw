//! The palettes of every theme and the default sizes. The only place with hex colors.

use super::types::{AccentPalette, Palette};

/// Corner radius of a small button, row or swatch.
pub const CONTROL_CORNER: f32 = 3.0;
/// Corner radius of a menu, tooltip or other floating surface, and of the
/// component library's buttons and inputs.
pub const SURFACE_CORNER: f32 = 5.0;
/// Corner radius of a dialog or notification.
pub(super) const DIALOG_CORNER: f32 = 7.0;

/// Aqua on the dark themes' surfaces.
const AQUA_ON_DARK: AccentPalette = AccentPalette {
    accent: 0x37e6c7,
    hover: 0x66eed6,
    active: 0x26c9ac,
    ink: 0x0c111d,
    tint: 0x456094,
};

/// Aqua on the light theme's surfaces.
const AQUA_ON_LIGHT: AccentPalette = AccentPalette {
    accent: 0x0e7d6f,
    hover: 0x129484,
    active: 0x0a675b,
    ink: 0xffffff,
    tint: 0x5274b3,
};

/// Dark.
pub(super) const DARK: Palette = Palette {
    light: false,
    background: 0x151619,
    panel: 0x202125,
    panel_header: 0x292a2f,
    title_bar: 0x323339,
    border: 0x131417,
    hover: 0x414249,
    text: 0xf4f4f5,
    text_muted: 0xbec0c9,
    accent: 0xffa453,
    accent_hover: 0xffb777,
    accent_active: 0xe68f43,
    accent_ink: 0x301803,
    tool_face: 0x35363d,
    tool_bevel: 0x44454e,
    tool_active_glyph: 0xffad64,
    active: 0x4d3b2e,
    selected: 0x35363a,
    step_on: 0xe0e6f4,
    step_on_alt: 0xffac9a,
    step_off: 0x41434b,
    step_off_alt: 0x57454a,
    grid_bar: 0x34353b,
    grid_beat: 0x2b2c31,
    grid_step: 0x212226,
    grid_row: 0x1c1d21,
    grid_row_alt: 0x16171a,
    ruler: 0x1b1c20,
    note: 0x79dcc2,
    note_selected: 0xf2847a,
    clip_pattern: 0x647194,
    clip_audio: 0x886884,
    clip_ink: 0xf8f8ff,
    clip_ink_inverse: 0x17151a,
    selection: 0xffa453,
    timeline_selection: 0xff5a50,
    playhead: 0xffa453,
    meter_low: 0x71c6ac,
    meter_mid: 0xe3d457,
    meter_high: 0xf0584c,
    muted: 0x5b5d67,
    led_on: 0x78d3b6,
    led_off: 0x101115,
    fader_cap: 0xd0d2dc,
    fader_cap_selected: 0xffa453,
    record: 0xff766f,
    lcd_face: 0x151619,
    lcd_digit: 0xf4f4f5,
    pale_field: 0x151619,
    pale_field_ink: 0xf4f4f5,
    white_key: 0xe6e7ef,
    black_key: 0x373840,
    success: 0x71c6ac,
    aqua: AQUA_ON_DARK,
};

/// Light.
pub(super) const LIGHT: Palette = Palette {
    light: true,
    background: 0xe8ebf1,
    panel: 0xf8f9fc,
    panel_header: 0xeff1f6,
    title_bar: 0xcfd6da,
    border: 0xd6dbe4,
    hover: 0xd5dce8,
    text: 0x191f2d,
    text_muted: 0x424d60,
    accent: 0xff9b43,
    accent_hover: 0xffad66,
    accent_active: 0xe6873a,
    accent_ink: 0x4a2003,
    tool_face: 0xffffff,
    tool_bevel: 0xd9dee7,
    tool_active_glyph: 0x883b00,
    active: 0xf9e6d7,
    selected: 0xe2e3e7,
    step_on: 0x435677,
    step_on_alt: 0xbb5944,
    step_off: 0xd6dce6,
    step_off_alt: 0xebd7d3,
    grid_bar: 0xd6dbe4,
    grid_beat: 0xdfe3ea,
    grid_step: 0xe5e9f1,
    grid_row: 0xf4f6fa,
    grid_row_alt: 0xe9ecf3,
    ruler: 0xdde3e6,
    note: 0x188573,
    note_selected: 0xd95b50,
    clip_pattern: 0xa9b4d2,
    clip_audio: 0xc9aec6,
    clip_ink: 0x182126,
    clip_ink_inverse: 0xf8f9fc,
    selection: 0xf0a040,
    timeline_selection: 0xff5a50,
    playhead: 0xff9b43,
    meter_low: 0x5e9a2c,
    meter_mid: 0xc9b21c,
    meter_high: 0xd8412f,
    muted: 0xb3bdc2,
    led_on: 0x157c6b,
    led_off: 0xc5ccd7,
    fader_cap: 0x566570,
    fader_cap_selected: 0xff9b43,
    record: 0xcf3f35,
    lcd_face: 0xe8ebf1,
    lcd_digit: 0x191f2d,
    pale_field: 0xe8ebf1,
    pale_field_ink: 0x191f2d,
    white_key: 0xfbfcfd,
    black_key: 0x435065,
    success: 0x5e9a2c,
    aqua: AQUA_ON_LIGHT,
};

/// Classic.
pub(super) const CLASSIC: Palette = Palette {
    light: false,
    background: 0x2d363c,
    panel: 0x465056,
    panel_header: 0x4b555b,
    title_bar: 0x4b555b,
    border: 0x364146,
    hover: 0x5b666c,
    text: 0xf2f5f7,
    text_muted: 0xe2e9ed,
    accent: 0xf0a040,
    accent_hover: 0xf5b462,
    accent_active: 0xd98a2e,
    accent_ink: 0x4a2003,
    tool_face: 0x353e43,
    tool_bevel: 0x566169,
    tool_active_glyph: 0xffdbab,
    active: 0x686052,
    selected: 0x576166,
    step_on: 0xd3e0e8,
    step_on_alt: 0xeccdc8,
    step_off: 0x5d676d,
    step_off_alt: 0x6a6263,
    grid_bar: 0x384249,
    grid_beat: 0x343e44,
    grid_step: 0x354249,
    grid_row: 0x334047,
    grid_row_alt: 0x3a474f,
    ruler: 0x262f35,
    note: 0x86d9ae,
    note_selected: 0xf2847a,
    clip_pattern: 0x6c7aa0,
    clip_audio: 0x8a6a86,
    clip_ink: 0xffffff,
    clip_ink_inverse: 0x12171a,
    selection: 0xf0a040,
    timeline_selection: 0xff5a50,
    playhead: 0xf0a040,
    meter_low: 0x7cb04c,
    meter_mid: 0xe3d457,
    meter_high: 0xf0584c,
    muted: 0x59636a,
    led_on: 0xa0dbb6,
    led_off: 0x1d2428,
    fader_cap: 0xc3cacf,
    fader_cap_selected: 0xf0a040,
    record: 0xf57f76,
    lcd_face: 0x2d363c,
    lcd_digit: 0xf2f5f7,
    pale_field: 0x2d363c,
    pale_field_ink: 0xf2f5f7,
    white_key: 0xdfe6eb,
    black_key: 0x3f474c,
    success: 0x7cb04c,
    aqua: AQUA_ON_DARK,
};

/// Lagoon.
pub(super) const LAGOON: Palette = Palette {
    light: false,
    background: 0x091d21,
    panel: 0x102c30,
    panel_header: 0x19383c,
    title_bar: 0x21444a,
    border: 0x081c1e,
    hover: 0x34565b,
    text: 0xecfaf6,
    text_muted: 0xbad5d2,
    accent: 0xffb563,
    accent_hover: 0xffc382,
    accent_active: 0xe69f52,
    accent_ink: 0x301803,
    tool_face: 0x25464b,
    tool_bevel: 0x32565b,
    tool_active_glyph: 0xffbf7c,
    active: 0x40473a,
    selected: 0x264144,
    step_on: 0xbaf3ed,
    step_on_alt: 0xffd195,
    step_off: 0x34575b,
    step_off_alt: 0x57514a,
    grid_bar: 0x224044,
    grid_beat: 0x1b3539,
    grid_step: 0x132b2f,
    grid_row: 0x10272a,
    grid_row_alt: 0x0b2023,
    ruler: 0x0c2327,
    note: 0x9cdfdd,
    note_selected: 0xf2847a,
    clip_pattern: 0x6c7aa0,
    clip_audio: 0x8a6a86,
    clip_ink: 0xf8f8ff,
    clip_ink_inverse: 0x17151a,
    selection: 0xffb563,
    timeline_selection: 0xff5a50,
    playhead: 0xffb563,
    meter_low: 0x71c6ac,
    meter_mid: 0xe3d457,
    meter_high: 0xf0584c,
    muted: 0x4a6b6f,
    led_on: 0x78d3b6,
    led_off: 0x071b1e,
    fader_cap: 0xd0d2dc,
    fader_cap_selected: 0xffb563,
    record: 0xff766f,
    lcd_face: 0x091d21,
    lcd_digit: 0xecfaf6,
    pale_field: 0x091d21,
    pale_field_ink: 0xecfaf6,
    white_key: 0xe4f1e9,
    black_key: 0x234044,
    success: 0x71c6ac,
    aqua: AQUA_ON_DARK,
};

pub(crate) mod sizes {
    /// Two 32 px rows, a 10 px gap and 5 px padding above and below.
    pub(crate) const TOOLBAR_HEIGHT: f32 = 84.0;
    pub(crate) const HINT_BAR_HEIGHT: f32 = 24.0;
    pub(crate) const BROWSER_ROW_HEIGHT: f32 = 24.0;
    /// Title bar of a floating panel.
    pub(crate) const PANEL_TITLE_HEIGHT: f32 = 30.0;
    /// Title bar of a view docked in the window, such as the playlist.
    pub(crate) const DOCKED_TITLE_HEIGHT: f32 = 24.0;
    /// Side of a tool in a title bar. It fits the lower, docked bar.
    pub(crate) const TITLE_TOOL: f32 = 20.0;
    pub(crate) const CHANNEL_ROW_HEIGHT: f32 = 31.0;
    pub(crate) const KNOB_SMALL: f32 = 22.0;
    pub(crate) const KNOB_LARGE: f32 = 36.0;
    pub(crate) const FADER_WIDTH: f32 = 24.0;
    pub(crate) const FADER_HEIGHT: f32 = 140.0;
    pub(crate) const METER_WIDTH: f32 = 10.0;
    pub(crate) const STEP_WIDTH: f32 = 14.0;
    pub(crate) const STEP_HEIGHT: f32 = 20.0;
    pub(crate) const PIANO_KEY_WIDTH: f32 = 74.0;
    pub(crate) const RULER_HEIGHT: f32 = 22.0;
    pub(crate) const TRACK_HEADER_WIDTH: f32 = 114.0;
    pub(crate) const TRACK_HEIGHT_SMALL: f32 = 28.0;
    pub(crate) const TRACK_HEIGHT_NORMAL: f32 = 54.0;
    pub(crate) const TRACK_HEIGHT_LARGE: f32 = 108.0;
}

/// Opacity of the selection rectangle.
pub(crate) const SELECTION_ALPHA: f32 = 0.3;
/// Opacity of the red time range tint over the ruler and clips.
pub(crate) const TIMELINE_SELECTION_ALPHA: f32 = 0.25;

/// WCAG relative luminance: weights of linear red, green and blue.
pub(super) const LUMINANCE_WEIGHTS: [f32; 3] = [0.2126, 0.7152, 0.0722];
/// WCAG contrast adds this to both luminances.
pub(super) const CONTRAST_FLARE: f32 = 0.05;
/// WCAG AA for lines and shapes, which pictures keep against their
/// background.
pub(super) const GRAPHIC_CONTRAST: f32 = 3.0;
/// Lightness step, and most steps, when an ink is darkened or lightened
/// until it reads.
pub(super) const LIGHTNESS_STEP: f32 = 0.02;
pub(super) const LIGHTNESS_STEPS: usize = 50;
/// sRGB decoding: the linear part ends here.
pub(super) const SRGB_LINEAR_MAX: f32 = 0.04045;
/// sRGB decoding: divisor of the linear part.
pub(super) const SRGB_LINEAR_SLOPE: f32 = 12.92;
/// sRGB decoding: offset of the curved part.
pub(super) const SRGB_OFFSET: f32 = 0.055;
/// sRGB decoding: exponent of the curved part.
pub(super) const SRGB_GAMMA: f32 = 2.4;
