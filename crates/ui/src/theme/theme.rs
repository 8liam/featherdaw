//! Building, reading and switching the theme global.

use gpui::component::theme::{Theme as ComponentTheme, ThemeMode};
use gpui::{App, Hsla, WindowAppearance, px, rgb};
use studio_core::{Rgb, ThemeChoice};

use super::component::apply;
use super::config::{
    CLASSIC, DARK, LAGOON, LIGHT, SELECTION_ALPHA, TIMELINE_SELECTION_ALPHA, sizes,
};
use super::contrast::legible_on;
use super::types::{
    AccentColors, AccentPalette, Palette, Theme, ThemeColors, ThemeSizes, ThemeStatus,
};

/// Registers the theme global with the default theme. Call after `gpui::init`
/// and before `AppState::init`.
pub fn init(cx: &mut App) {
    show(ThemeChoice::default(), ThemeChoice::default(), cx);
}

/// The registered theme. `init` must have run.
pub fn theme(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

/// The user's pick and the theme on screen. `init` must have run.
pub fn theme_status(cx: &App) -> ThemeStatus {
    *cx.global::<ThemeStatus>()
}

/// Switches to `choice` and repaints every window. `System` takes the
/// operating system's appearance now; pass later changes to
/// `follow_appearance`.
pub fn set_theme(choice: ThemeChoice, cx: &mut App) {
    // Native title bars and file dialogs follow the theme. `None` goes back
    // to the system, so it comes before the read below.
    cx.set_window_appearance(match choice {
        ThemeChoice::System => None,
        fixed if palette(fixed).light => Some(WindowAppearance::Light),
        _ => Some(WindowAppearance::Dark),
    });
    let shown = resolve(choice, cx.window_appearance());
    show(choice, shown, cx);
}

/// Follows a change of the operating system's appearance. Does nothing
/// unless the user picked `System`.
pub fn follow_appearance(appearance: WindowAppearance, cx: &mut App) {
    let status = theme_status(cx);
    let shown = resolve(status.choice, appearance);
    if shown != status.shown {
        show(status.choice, shown, cx);
    }
}

pub(super) fn resolve(choice: ThemeChoice, appearance: WindowAppearance) -> ThemeChoice {
    match (choice, appearance) {
        (ThemeChoice::System, WindowAppearance::Light | WindowAppearance::VibrantLight) => {
            ThemeChoice::Light
        }
        (ThemeChoice::System, WindowAppearance::Dark | WindowAppearance::VibrantDark) => {
            ThemeChoice::Dark
        }
        (fixed, _) => fixed,
    }
}

fn show(choice: ThemeChoice, shown: ThemeChoice, cx: &mut App) {
    let palette = palette(shown);
    let theme = Theme::new(palette);
    cx.set_global(theme);
    cx.set_global(ThemeStatus { choice, shown });
    let mode = if palette.light {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    // `change` reloads the registered colors, so the studio palette goes on
    // in a second edit. Both refresh every window, past cached views too.
    ComponentTheme::change(mode, None, cx);
    ComponentTheme::update(cx, |component| apply(component, &theme.colors));
}

/// The colors of a shown theme. `System` is resolved before this.
pub(super) fn palette(shown: ThemeChoice) -> &'static Palette {
    match shown {
        ThemeChoice::Dark | ThemeChoice::System => &DARK,
        ThemeChoice::Light => &LIGHT,
        ThemeChoice::Classic => &CLASSIC,
        ThemeChoice::Lagoon => &LAGOON,
    }
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl AccentColors {
    fn new(palette: AccentPalette) -> Self {
        Self {
            accent: hex(palette.accent),
            hover: hex(palette.hover),
            active: hex(palette.active),
            ink: hex(palette.ink),
            tint: hex(palette.tint),
        }
    }
}

impl Theme {
    /// Converts a color stored in a project.
    pub fn project_color(color: Rgb) -> Hsla {
        hex(color.0)
    }

    pub(super) fn new(palette: &Palette) -> Self {
        let surfaces = [
            palette.background,
            palette.panel,
            palette.panel_header,
            palette.title_bar,
            palette.tool_face,
        ];
        let accent = hex(palette.accent);
        Self {
            colors: ThemeColors {
                background: hex(palette.background),
                panel: hex(palette.panel),
                panel_header: hex(palette.panel_header),
                title_bar: hex(palette.title_bar),
                border: hex(palette.border),
                hover: hex(palette.hover),
                text: hex(palette.text),
                text_muted: hex(palette.text_muted),
                accent,
                accent_hover: hex(palette.accent_hover),
                accent_active: hex(palette.accent_active),
                accent_ink: hex(palette.accent_ink),
                tool_face: hex(palette.tool_face),
                tool_bevel: hex(palette.tool_bevel),
                tool_active_glyph: hex(palette.tool_active_glyph),
                active: hex(palette.active),
                selected: hex(palette.selected),
                step_on: hex(palette.step_on),
                step_on_alt: hex(palette.step_on_alt),
                step_off: hex(palette.step_off),
                step_off_alt: hex(palette.step_off_alt),
                grid_bar: hex(palette.grid_bar),
                grid_beat: hex(palette.grid_beat),
                grid_step: hex(palette.grid_step),
                grid_row: hex(palette.grid_row),
                grid_row_alt: hex(palette.grid_row_alt),
                ruler: hex(palette.ruler),
                note: hex(palette.note),
                note_selected: hex(palette.note_selected),
                clip_pattern: hex(palette.clip_pattern),
                clip_audio: hex(palette.clip_audio),
                clip_ink: hex(palette.clip_ink),
                clip_ink_inverse: hex(palette.clip_ink_inverse),
                selection: hex(palette.selection).opacity(SELECTION_ALPHA),
                timeline_selection: hex(palette.timeline_selection)
                    .opacity(TIMELINE_SELECTION_ALPHA),
                playhead: hex(palette.playhead),
                meter_low: hex(palette.meter_low),
                meter_mid: hex(palette.meter_mid),
                meter_high: hex(palette.meter_high),
                muted: hex(palette.muted),
                led_on: hex(palette.led_on),
                led_off: hex(palette.led_off),
                fader_cap: hex(palette.fader_cap),
                fader_cap_selected: hex(palette.fader_cap_selected),
                record: hex(palette.record),
                lcd_face: hex(palette.lcd_face),
                lcd_digit: hex(palette.lcd_digit),
                pale_field: hex(palette.pale_field),
                pale_field_ink: hex(palette.pale_field_ink),
                white_key: hex(palette.white_key),
                black_key: hex(palette.black_key),
                success: hex(palette.success),
                aqua: AccentColors::new(palette.aqua),
                focus: surfaces
                    .into_iter()
                    .fold(accent, |ink, surface| legible_on(ink, hex(surface))),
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
                panel_title_height: px(sizes::PANEL_TITLE_HEIGHT),
                docked_title_height: px(sizes::DOCKED_TITLE_HEIGHT),
                title_tool: px(sizes::TITLE_TOOL),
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
