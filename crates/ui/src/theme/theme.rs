//! Building and reading the theme global.

use gpui::component::theme::{Theme as ComponentTheme, ThemeMode};
use gpui::{App, Hsla, px, rgb};
use studio_core::Rgb;

use super::component::apply;
use super::config::{SELECTION_ALPHA, TIMELINE_SELECTION_ALPHA, colors, sizes};
use super::types::{Theme, ThemeColors, ThemeSizes};

/// Registers the theme global. Call after `gpui::init` and before `AppState::init`.
pub fn init(cx: &mut App) {
    ComponentTheme::change(ThemeMode::Dark, None, cx);
    // `change` reloads the registered colors, so the studio palette goes on in a second edit.
    ComponentTheme::update(cx, apply);
    cx.set_global(Theme::dark());
}

/// The registered theme. `init` must have run.
pub fn theme(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

pub(super) fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl Theme {
    /// Converts a color stored in a project.
    pub fn project_color(color: Rgb) -> Hsla {
        hex(color.0)
    }

    fn dark() -> Self {
        Self {
            colors: ThemeColors {
                background: hex(colors::BACKGROUND),
                panel: hex(colors::PANEL),
                panel_header: hex(colors::PANEL_HEADER),
                title_bar: hex(colors::TITLE_BAR),
                border: hex(colors::BORDER),
                hover: hex(colors::HOVER),
                text: hex(colors::TEXT),
                text_muted: hex(colors::TEXT_MUTED),
                accent: hex(colors::ACCENT),
                accent_ink: hex(colors::ACCENT_INK),
                tool_face: hex(colors::TOOL_FACE),
                tool_bevel: hex(colors::TOOL_BEVEL),
                tool_active_glyph: hex(colors::TOOL_ACTIVE_GLYPH),
                step_on: hex(colors::STEP_ON),
                step_on_alt: hex(colors::STEP_ON_ALT),
                step_off: hex(colors::STEP_OFF),
                step_off_alt: hex(colors::STEP_OFF_ALT),
                grid_bar: hex(colors::GRID_BAR),
                grid_beat: hex(colors::GRID_BEAT),
                grid_step: hex(colors::GRID_STEP),
                grid_row: hex(colors::GRID_ROW),
                grid_row_alt: hex(colors::GRID_ROW_ALT),
                ruler: hex(colors::RULER),
                note: hex(colors::NOTE),
                note_selected: hex(colors::NOTE_SELECTED),
                clip_pattern: hex(colors::CLIP_PATTERN),
                clip_audio: hex(colors::CLIP_AUDIO),
                clip_ink: hex(colors::CLIP_INK),
                selection: hex(colors::SELECTION).opacity(SELECTION_ALPHA),
                timeline_selection: hex(colors::TIMELINE_SELECTION)
                    .opacity(TIMELINE_SELECTION_ALPHA),
                playhead: hex(colors::PLAYHEAD),
                meter_low: hex(colors::METER_LOW),
                meter_mid: hex(colors::METER_MID),
                meter_high: hex(colors::METER_HIGH),
                muted: hex(colors::MUTED),
                led_on: hex(colors::LED_ON),
                led_off: hex(colors::LED_OFF),
                fader_cap: hex(colors::FADER_CAP),
                fader_cap_selected: hex(colors::FADER_CAP_SELECTED),
                record: hex(colors::RECORD),
                lcd_face: hex(colors::LCD_FACE),
                lcd_digit: hex(colors::LCD_DIGIT),
                pale_field: hex(colors::PALE_FIELD),
                pale_field_ink: hex(colors::PALE_FIELD_INK),
            },
            sizes: ThemeSizes {
                toolbar_height: px(sizes::TOOLBAR_HEIGHT),
                hint_bar_height: px(sizes::HINT_BAR_HEIGHT),
                browser_row_height: px(sizes::BROWSER_ROW_HEIGHT),
                channel_row_height: px(sizes::CHANNEL_ROW_HEIGHT),
                knob_small: px(sizes::KNOB_SMALL),
                knob_large: px(sizes::KNOB_LARGE),
                fader_width: px(sizes::FADER_WIDTH),
                fader_height: px(sizes::FADER_HEIGHT),
                meter_width: px(sizes::METER_WIDTH),
                step_width: px(sizes::STEP_WIDTH),
                step_height: px(sizes::STEP_HEIGHT),
                piano_key_width: px(sizes::PIANO_KEY_WIDTH),
                ruler_height: px(sizes::RULER_HEIGHT),
                track_header_width: px(sizes::TRACK_HEADER_WIDTH),
                track_height_small: px(sizes::TRACK_HEIGHT_SMALL),
                track_height_normal: px(sizes::TRACK_HEIGHT_NORMAL),
                track_height_large: px(sizes::TRACK_HEIGHT_LARGE),
            },
        }
    }
}
