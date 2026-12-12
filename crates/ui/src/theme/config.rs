//! The FL-like slate palette and the default sizes. The only place with hex colors.

pub(crate) mod colors {
    pub(crate) const BACKGROUND: u32 = 0x34424a;
    pub(crate) const PANEL: u32 = 0x4e585e;
    pub(crate) const PANEL_HEADER: u32 = 0x545d62;
    pub(crate) const TITLE_BAR: u32 = 0x545e63;
    pub(crate) const BORDER: u32 = 0x1f272b;
    pub(crate) const HOVER: u32 = 0x667177;
    pub(crate) const TEXT: u32 = 0xf4f7f9;
    pub(crate) const TEXT_MUTED: u32 = 0xb7c1c7;
    pub(crate) const ACCENT: u32 = 0xf0a040;
    pub(crate) const ACCENT_HOVER: u32 = 0xf5b462;
    pub(crate) const ACCENT_ACTIVE: u32 = 0xd98a2e;
    pub(crate) const ACCENT_INK: u32 = 0x5a2604;
    pub(crate) const TOOL_FACE: u32 = 0x3d464b;
    pub(crate) const TOOL_BEVEL: u32 = 0x737e84;
    pub(crate) const TOOL_ACTIVE_GLYPH: u32 = 0xffd84a;
    pub(crate) const STEP_ON: u32 = 0xd1e3ee;
    pub(crate) const STEP_ON_ALT: u32 = 0xfdccce;
    pub(crate) const STEP_OFF: u32 = 0x636a6e;
    pub(crate) const STEP_OFF_ALT: u32 = 0x756263;
    pub(crate) const GRID_ROW: u32 = 0x2e4c58;
    pub(crate) const GRID_ROW_ALT: u32 = 0x36535f;
    pub(crate) const GRID_BAR: u32 = 0x142229;
    pub(crate) const GRID_BEAT: u32 = 0x1f343d;
    pub(crate) const GRID_STEP: u32 = 0x284049;
    pub(crate) const RULER: u32 = 0x1e333d;
    pub(crate) const NOTE: u32 = 0xa4f6c8;
    pub(crate) const NOTE_SELECTED: u32 = 0xf2847a;
    pub(crate) const CLIP_PATTERN: u32 = 0x6c7aa0;
    pub(crate) const CLIP_AUDIO: u32 = 0x8a6a86;
    pub(crate) const CLIP_INK: u32 = 0xffffff;
    pub(crate) const SELECTION: u32 = 0xf0a040;
    pub(crate) const TIMELINE_SELECTION: u32 = 0xff5a50;
    pub(crate) const PLAYHEAD: u32 = 0x8ad952;
    pub(crate) const METER_LOW: u32 = 0x6fb037;
    pub(crate) const METER_MID: u32 = 0xf5e93b;
    pub(crate) const METER_HIGH: u32 = 0xff4a3d;
    pub(crate) const MUTED: u32 = 0x5a6368;
    pub(crate) const LED_ON: u32 = 0xc4ff68;
    pub(crate) const LED_OFF: u32 = 0x3a4347;
    pub(crate) const FADER_CAP: u32 = 0xbfc4cf;
    pub(crate) const FADER_CAP_SELECTED: u32 = 0x6fb037;
    pub(crate) const RECORD: u32 = 0xff756d;
    pub(crate) const LCD_FACE: u32 = 0x647879;
    pub(crate) const LCD_DIGIT: u32 = 0xe6f6fb;
    pub(crate) const PALE_FIELD: u32 = 0xe2f2fa;
    pub(crate) const PALE_FIELD_INK: u32 = 0x1c2a30;
    pub(crate) const SUCCESS: u32 = 0x6fb037;
}

pub(crate) mod sizes {
    /// Two 30 px rows, a 2 px gap and 2 px padding above and below.
    pub(crate) const TOOLBAR_HEIGHT: f32 = 66.0;
    pub(crate) const HINT_BAR_HEIGHT: f32 = 24.0;
    pub(crate) const BROWSER_ROW_HEIGHT: f32 = 20.0;
    pub(crate) const CHANNEL_ROW_HEIGHT: f32 = 32.0;
    pub(crate) const KNOB_SMALL: f32 = 22.0;
    pub(crate) const KNOB_LARGE: f32 = 36.0;
    pub(crate) const FADER_WIDTH: f32 = 24.0;
    pub(crate) const FADER_HEIGHT: f32 = 140.0;
    pub(crate) const METER_WIDTH: f32 = 10.0;
    pub(crate) const STEP_WIDTH: f32 = 18.0;
    pub(crate) const STEP_HEIGHT: f32 = 26.0;
    pub(crate) const PIANO_KEY_WIDTH: f32 = 64.0;
    pub(crate) const RULER_HEIGHT: f32 = 20.0;
    pub(crate) const TRACK_HEADER_WIDTH: f32 = 140.0;
    pub(crate) const TRACK_HEIGHT_SMALL: f32 = 28.0;
    pub(crate) const TRACK_HEIGHT_NORMAL: f32 = 48.0;
    pub(crate) const TRACK_HEIGHT_LARGE: f32 = 96.0;
}

/// Opacity of the selection rectangle.
pub(crate) const SELECTION_ALPHA: f32 = 0.3;
/// Opacity of the red time range tint over the ruler and clips.
pub(crate) const TIMELINE_SELECTION_ALPHA: f32 = 0.25;
/// Opacity of the orange highlight behind the active list or menu row.
pub(crate) const LIST_ACTIVE_ALPHA: f32 = 0.35;
