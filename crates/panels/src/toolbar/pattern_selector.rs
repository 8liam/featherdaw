//! Pattern selector: options arrow, pale name field with the picker, and the
//! add button.

use gpui::component::{
    Sizable as _,
    button::{ButtonCustomVariant, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{App, IntoElement, ParentElement as _, Styled as _, div, px};
use studio_core::PatternId;
use studio_state::AppState;
use studio_state::actions::{
    ClonePattern, DeletePattern, FirstEmptyPattern, InsertPattern, MovePatternDown, MovePatternUp,
    NextEmptyPattern, NextPattern, PrevPattern, RenamePattern,
};
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, theme};

use super::config::{
    BUTTON_GAP, MENU_HEIGHT, NO_PATTERN, PATTERN_ADD_HINT, PATTERN_CLONE, PATTERN_DELETE,
    PATTERN_FIRST_EMPTY, PATTERN_HINT, PATTERN_INSERT, PATTERN_MENU_HINT, PATTERN_MOVE_DOWN,
    PATTERN_MOVE_UP, PATTERN_NEXT, PATTERN_PREVIOUS, PATTERN_RENAME, PATTERN_WIDTH,
};

pub(crate) fn pattern_selector(current: PatternId, cx: &App) -> impl IntoElement {
    let app = AppState::global(cx);
    let colors = theme(cx).colors;
    let name = app
        .project
        .read(cx)
        .project()
        .pattern(current)
        .map_or(NO_PATTERN, |pattern| pattern.name.as_str())
        .to_owned();
    let pale = ButtonCustomVariant::new(cx)
        .color(colors.pale_field)
        .foreground(colors.pale_field_ink)
        .hover(colors.pale_field.blend(colors.pale_field_ink.opacity(0.08)))
        .active(colors.pale_field.blend(colors.pale_field_ink.opacity(0.16)));
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BUTTON_GAP))
        .child(
            studio_ui::button("pattern-options")
                .small()
                .compact()
                .w(px(30.))
                .h(px(28.))
                .ghost()
                .child(FlGlyph::new(FlIcon::MenuTriangle).color(colors.text))
                .tip(PATTERN_MENU_HINT)
                .dropdown_menu(|menu, _, _| {
                    menu.menu(PATTERN_NEXT, Box::new(NextPattern))
                        .menu(PATTERN_PREVIOUS, Box::new(PrevPattern))
                        .menu(PATTERN_FIRST_EMPTY, Box::new(FirstEmptyPattern))
                        .separator()
                        .menu(PATTERN_CLONE, Box::new(ClonePattern))
                        .menu(PATTERN_RENAME, Box::new(RenamePattern))
                        .menu(PATTERN_INSERT, Box::new(InsertPattern))
                        .menu(PATTERN_DELETE, Box::new(DeletePattern))
                        .separator()
                        .menu(PATTERN_MOVE_UP, Box::new(MovePatternUp))
                        .menu(PATTERN_MOVE_DOWN, Box::new(MovePatternDown))
                }),
        )
        .child(
            studio_ui::button("pattern-selector")
                .small()
                .compact()
                .w(px(30.))
                .h(px(28.))
                .custom(pale)
                .w(px(PATTERN_WIDTH))
                .label(name)
                .tip(PATTERN_HINT)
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
                }),
        )
        .child(
            studio_ui::button("pattern-add")
                .small()
                .compact()
                .w(px(30.))
                .h(px(28.))
                .ghost()
                .child(FlGlyph::new(FlIcon::Add).color(colors.text))
                .action_tip(PATTERN_ADD_HINT, Some(std::rc::Rc::new(NextEmptyPattern)))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NextEmptyPattern), cx)),
        )
}
