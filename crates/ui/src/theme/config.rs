//! The dark FL-like palette and the default sizes. The only place with hex colors.

pub(crate) mod colors {
    pub(crate) const BACKGROUND: u32 = 0x23292d;
    pub(crate) const PANEL: u32 = 0x2e353a;
    pub(crate) const PANEL_HEADER: u32 = 0x3a4248;
    pub(crate) const BORDER: u32 = 0x14181b;
    pub(crate) const TEXT: u32 = 0xd5dde2;
    pub(crate) const TEXT_MUTED: u32 = 0xa6b1b8;
    pub(crate) const ACCENT: u32 = 0xf2913d;
    pub(crate) const STEP_ON: u32 = 0x8fd46a;
    pub(crate) const STEP_OFF: u32 = 0x56616a;
    pub(crate) const STEP_OFF_ALT: u32 = 0x6b565a;
    pub(crate) const GRID_BAR: u32 = 0x0b0e10;
    pub(crate) const GRID_BEAT: u32 = 0x161b1e;
    pub(crate) const GRID_STEP: u32 = 0x1b2024;
    pub(crate) const NOTE: u32 = 0xa4dc8c;
    pub(crate) const NOTE_SELECTED: u32 = 0xe8705f;
    pub(crate) const CLIP_PATTERN: u32 = 0x6a9c7a;
    pub(crate) const CLIP_AUDIO: u32 = 0x5f86a8;
    pub(crate) const CLIP_INK: u32 = 0xf1f5f7;
    pub(crate) const SELECTION: u32 = 0xf2913d;
    pub(crate) const PLAYHEAD: u32 = 0xf5a623;
    pub(crate) const METER_LOW: u32 = 0x6fcf5a;
    pub(crate) const METER_MID: u32 = 0xe8c547;
    pub(crate) const METER_HIGH: u32 = 0xe5534b;
    pub(crate) const MUTED: u32 = 0x4a5257;
}

pub(crate) mod sizes {
    pub(crate) const TOOLBAR_HEIGHT: f32 = 56.0;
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
