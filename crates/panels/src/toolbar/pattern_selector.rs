//! Current pattern and the pattern picker.

use gpui::component::{
    Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{App, IntoElement, Styled as _, px};
use studio_core::PatternId;
use studio_state::AppState;

use super::config::{MENU_HEIGHT, NO_PATTERN, PATTERN_WIDTH};

pub(crate) fn pattern_selector(current: PatternId, cx: &App) -> impl IntoElement {
    let app = AppState::global(cx);
    let name = app
        .project
        .read(cx)
        .project()
        .pattern(current)
        .map_or(NO_PATTERN, |pattern| pattern.name.as_str())
        .to_owned();
    Button::new("pattern-selector")
        .small()
        .w(px(PATTERN_WIDTH))
        .label(name)
        .tooltip("Select pattern")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, cx| {
            let app = AppState::global(cx);
            let project = app.project.read(cx).project();
            let workspace = &app.workspace;
            if project.patterns.is_empty() {
                return menu.label(NO_PATTERN);
            }
            project.patterns.iter().fold(
                menu.scrollable(true).max_h(px(MENU_HEIGHT)),
                |menu, pattern| {
                    let id = pattern.id;
                    let workspace = workspace.clone();
                    menu.item(
                        PopupMenuItem::new(pattern.name.clone())
                            .checked(current == id)
                            .on_click(move |_, _, cx| {
                                workspace.update(cx, |workspace, cx| {
                                    workspace.set_current_pattern(id, cx)
                                })
                            }),
                    )
                },
            )
        })
}
