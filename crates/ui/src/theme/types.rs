//! Theme types.

use gpui::{Global, Hsla, Pixels};

/// All tokens used by components.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// Colors.
    pub colors: ThemeColors,
    /// Sizes.
    pub sizes: ThemeSizes,
}

impl Global for Theme {}

/// Color tokens.
#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    /// Window background.
    pub background: Hsla,
    /// Panel body.
    pub panel: Hsla,
    /// Panel title bar and toolbar.
    pub panel_header: Hsla,
    /// Borders and dividers.
    pub border: Hsla,
    /// Main text.
    pub text: Hsla,
    /// Secondary text.
    pub text_muted: Hsla,
    /// Orange accent.
    pub accent: Hsla,
    /// Lit step.
    pub step_on: Hsla,
    /// Unlit step.
    pub step_off: Hsla,
    /// Unlit step in every other beat group.
    pub step_off_alt: Hsla,
    /// Bar lines.
    pub grid_bar: Hsla,
    /// Beat lines.
    pub grid_beat: Hsla,
    /// Step lines.
    pub grid_step: Hsla,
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
    /// Selection rectangle, drawn translucent.
    pub selection: Hsla,
    /// Playhead line.
    pub playhead: Hsla,
    /// Meter below the warning zone.
    pub meter_low: Hsla,
    /// Meter warning zone.
    pub meter_mid: Hsla,
    /// Meter clip zone.
    pub meter_high: Hsla,
    /// Muted items.
    pub muted: Hsla,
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
