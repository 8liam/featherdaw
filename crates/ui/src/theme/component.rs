//! The gpui-component palette, so buttons, menus, inputs and dialogs match the studio.

use gpui::component::theme::{Theme as ComponentTheme, ThemeColor};

use super::config::{LIST_ACTIVE_ALPHA, SELECTION_ALPHA, colors};
use super::theme::hex;

/// Overwrites the component colors with studio tokens.
pub(super) fn apply(theme: &mut ComponentTheme) {
    let colors = &mut theme.colors;
    surfaces(colors);
    buttons(colors);
    lists(colors);
    states(colors);
}

fn surfaces(theme: &mut ThemeColor) {
    let panel = hex(colors::PANEL);
    let header = hex(colors::PANEL_HEADER);
    let border = hex(colors::BORDER);
    let text = hex(colors::TEXT);
    let muted = hex(colors::TEXT_MUTED);
    theme.background = hex(colors::BACKGROUND);
    theme.foreground = text;
    theme.border = border;
    theme.window_border = border;
    theme.input = hex(colors::TOOL_BEVEL);
    theme.ring = hex(colors::ACCENT);
    theme.caret = text;
    theme.selection = hex(colors::SELECTION).opacity(SELECTION_ALPHA);
    theme.popover = panel;
    theme.popover_foreground = text;
    theme.muted = header;
    theme.muted_foreground = muted;
    theme.accent = hex(colors::HOVER);
    theme.accent_foreground = text;
    theme.title_bar = hex(colors::TITLE_BAR);
    theme.title_bar_border = border;
    theme.status_bar = header;
    theme.status_bar_border = border;
    theme.sidebar = panel;
    theme.sidebar_border = border;
    theme.sidebar_foreground = text;
    theme.tab_bar = header;
    theme.tab = header;
    theme.tab_foreground = muted;
    theme.tab_active = panel;
    theme.tab_active_foreground = text;
    theme.group_box = header;
    theme.group_box_foreground = text;
    theme.scrollbar_thumb = hex(colors::TOOL_BEVEL);
    theme.scrollbar_thumb_hover = hex(colors::TEXT_MUTED);
    theme.link = hex(colors::ACCENT);
    theme.link_hover = hex(colors::ACCENT_HOVER);
    theme.link_active = hex(colors::ACCENT_ACTIVE);
}

fn buttons(theme: &mut ThemeColor) {
    let face = hex(colors::TOOL_FACE);
    let hover = hex(colors::HOVER);
    let text = hex(colors::TEXT);
    theme.button = face;
    theme.button_hover = hover;
    theme.button_active = hex(colors::PANEL_HEADER);
    theme.button_foreground = text;
    theme.secondary = face;
    theme.secondary_hover = hover;
    theme.secondary_active = hex(colors::PANEL_HEADER);
    theme.secondary_foreground = text;
    theme.button_secondary = face;
    theme.button_secondary_hover = hover;
    theme.button_secondary_active = hex(colors::PANEL_HEADER);
    theme.button_secondary_foreground = text;
    theme.primary = hex(colors::ACCENT);
    theme.primary_hover = hex(colors::ACCENT_HOVER);
    theme.primary_active = hex(colors::ACCENT_ACTIVE);
    theme.primary_foreground = hex(colors::ACCENT_INK);
    theme.button_primary = theme.primary;
    theme.button_primary_hover = theme.primary_hover;
    theme.button_primary_active = theme.primary_active;
    theme.button_primary_foreground = theme.primary_foreground;
    theme.switch = face;
    theme.switch_thumb = hex(colors::FADER_CAP);
    theme.slider_bar = hex(colors::ACCENT);
    theme.slider_thumb = hex(colors::FADER_CAP);
    theme.progress_bar = hex(colors::ACCENT);
}

fn lists(theme: &mut ThemeColor) {
    let panel = hex(colors::PANEL);
    let header = hex(colors::PANEL_HEADER);
    let hover = hex(colors::HOVER);
    let active = hex(colors::ACCENT).opacity(LIST_ACTIVE_ALPHA);
    theme.list = panel;
    theme.list_even = panel;
    theme.list_head = header;
    theme.list_hover = hover;
    theme.list_active = active;
    theme.list_active_border = hex(colors::ACCENT);
    theme.table = panel;
    theme.table_even = panel;
    theme.table_head = header;
    theme.table_head_foreground = hex(colors::TEXT);
    theme.table_hover = hover;
    theme.table_active = active;
    theme.table_active_border = hex(colors::ACCENT);
    theme.table_row_border = hex(colors::BORDER);
}

fn states(theme: &mut ThemeColor) {
    theme.danger = hex(colors::RECORD);
    theme.success = hex(colors::SUCCESS);
    theme.warning = hex(colors::METER_MID);
    theme.drag_border = hex(colors::ACCENT);
    theme.drop_target = hex(colors::ACCENT).opacity(SELECTION_ALPHA);
}
