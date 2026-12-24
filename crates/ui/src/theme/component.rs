//! The gpui-component palette, so buttons, menus, inputs and dialogs match the studio.

use gpui::component::theme::{Theme as ComponentTheme, ThemeColor};
use gpui::px;

use super::config::{DIALOG_CORNER, SELECTION_ALPHA, SURFACE_CORNER};
use super::types::ThemeColors;

/// Overwrites the component colors and corners with studio tokens.
pub(super) fn apply(theme: &mut ComponentTheme, colors: &ThemeColors) {
    surfaces(&mut theme.colors, colors);
    buttons(&mut theme.colors, colors);
    lists(&mut theme.colors, colors);
    states(&mut theme.colors, colors);
    theme.radius = px(SURFACE_CORNER);
    theme.radius_lg = px(DIALOG_CORNER);
}

fn surfaces(theme: &mut ThemeColor, colors: &ThemeColors) {
    let panel = colors.panel;
    let header = colors.panel_header;
    let border = colors.border;
    let text = colors.text;
    let muted = colors.text_muted;
    theme.background = colors.background;
    theme.foreground = text;
    theme.border = border;
    theme.window_border = border;
    theme.input = colors.tool_bevel;
    theme.ring = colors.focus;
    theme.caret = text;
    theme.selection = colors.selection;
    theme.popover = panel;
    theme.popover_foreground = text;
    theme.muted = header;
    theme.muted_foreground = muted;
    theme.accent = colors.hover;
    theme.accent_foreground = text;
    theme.title_bar = colors.title_bar;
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
    theme.scrollbar_thumb = colors.tool_bevel;
    theme.scrollbar_thumb_hover = colors.text_muted;
    theme.link = colors.accent;
    theme.link_hover = colors.accent_hover;
    theme.link_active = colors.accent_active;
}

fn buttons(theme: &mut ThemeColor, colors: &ThemeColors) {
    let face = colors.tool_face;
    let hover = colors.hover;
    let text = colors.text;
    theme.button = face;
    theme.button_hover = hover;
    theme.button_active = colors.panel_header;
    theme.button_foreground = text;
    theme.secondary = face;
    theme.secondary_hover = hover;
    theme.secondary_active = colors.panel_header;
    theme.secondary_foreground = text;
    theme.button_secondary = face;
    theme.button_secondary_hover = hover;
    theme.button_secondary_active = colors.panel_header;
    theme.button_secondary_foreground = text;
    theme.primary = colors.accent;
    theme.primary_hover = colors.accent_hover;
    theme.primary_active = colors.accent_active;
    theme.primary_foreground = colors.accent_ink;
    theme.button_primary = theme.primary;
    theme.button_primary_hover = theme.primary_hover;
    theme.button_primary_active = theme.primary_active;
    theme.button_primary_foreground = theme.primary_foreground;
    theme.switch = face;
    theme.switch_thumb = colors.fader_cap;
    theme.slider_bar = colors.accent;
    theme.slider_thumb = colors.fader_cap;
    theme.progress_bar = colors.accent;
}

fn lists(theme: &mut ThemeColor, colors: &ThemeColors) {
    let panel = colors.panel;
    let header = colors.panel_header;
    let hover = colors.hover;
    let active = colors.selected;
    theme.list = panel;
    theme.list_even = panel;
    theme.list_head = header;
    theme.list_hover = hover;
    theme.list_active = active;
    theme.list_active_border = colors.accent;
    theme.table = panel;
    theme.table_even = panel;
    theme.table_head = header;
    theme.table_head_foreground = colors.text;
    theme.table_hover = hover;
    theme.table_active = active;
    theme.table_active_border = colors.accent;
    theme.table_row_border = colors.border;
}

fn states(theme: &mut ThemeColor, colors: &ThemeColors) {
    theme.danger = colors.record;
    theme.success = colors.success;
    theme.warning = colors.meter_mid;
    theme.drag_border = colors.accent;
    theme.drop_target = colors.accent.opacity(SELECTION_ALPHA);
}
