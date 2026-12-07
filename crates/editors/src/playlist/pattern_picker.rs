//! Pattern list and drag source.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle,
    Window, div, uniform_list,
};
use studio_state::{AppState, types::DraggedPattern};
use studio_ui::{Theme, theme};

struct PatternDrag {
    name: SharedString,
}

impl Render for PatternDrag {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .px_2()
            .py_1()
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.name.clone())
    }
}

pub(crate) fn picker(
    width: gpui::Pixels,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = theme(cx).colors;
    let state = AppState::global(cx);
    let project = state.project.clone();
    let workspace = state.workspace.clone();
    let count = project.read(cx).project().patterns.len();
    let scroll = window
        .use_keyed_state("pattern-picker-scroll", cx, |_, _| {
            UniformListScrollHandle::new()
        })
        .read(cx)
        .clone();
    div()
        .w(width)
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(colors.panel)
        .border_r_1()
        .border_color(colors.border)
        .child(
            div()
                .px_2()
                .py_1()
                .text_color(colors.text_muted)
                .child(label),
        )
        .child(
            uniform_list("patterns", count, move |range, _, cx| {
                let patterns = &project.read(cx).project().patterns;
                let current = workspace.read(cx).current_pattern;
                range
                    .filter_map(|index| {
                        let pattern = patterns.get(index)?;
                        let id = pattern.id;
                        let name: SharedString = pattern.name.clone().into();
                        let drag_name = name.clone();
                        let workspace = workspace.clone();
                        let color = Theme::project_color(pattern.color);
                        Some(
                            div()
                                .id(("pattern", id.0 as usize))
                                .h(theme(cx).sizes.browser_row_height)
                                .flex()
                                .items_center()
                                .px_2()
                                .truncate()
                                .cursor_pointer()
                                .border_l_2()
                                .border_color(color)
                                .when(id == current, |this| this.bg(colors.panel_header))
                                .hover(|style| style.bg(colors.step_off))
                                .on_click(move |_, _, cx| {
                                    workspace.update(cx, |workspace, cx| {
                                        workspace.set_current_pattern(id, cx)
                                    })
                                })
                                .on_drag(DraggedPattern { pattern: id }, move |_, _, _, cx| {
                                    cx.new(|_| PatternDrag {
                                        name: drag_name.clone(),
                                    })
                                })
                                .child(name),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .flex_1()
            .min_h_0()
            .track_scroll(&scroll),
        )
        .into_any_element()
}
