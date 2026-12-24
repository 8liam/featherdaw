//! The sandbox choice of a hosted plugin and what its slot shows after a
//! crash.

mod config;

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_core::{Edit, ProcessorKey};
use studio_state::AppState;
use studio_ui::{TooltipExt as _, theme};

use config::*;

/// The "crashed: reload" button of `key`, or `None` while its plugin runs.
pub(crate) fn crash_badge(key: ProcessorKey, cx: &App) -> Option<AnyElement> {
    let reason = AppState::global(cx)
        .engine
        .read(cx)
        .processors()
        .crashed(key)?;
    let colors = theme(cx).colors;
    Some(
        div()
            .id("plugin-crashed")
            .debug_selector(|| "plugin-crashed".into())
            .flex_none()
            .px_1()
            .rounded(px(studio_ui::CONTROL_CORNER))
            .text_xs()
            .border_1()
            .border_color(colors.record)
            .text_color(colors.record)
            .cursor_pointer()
            .tip(format!("{CRASHED_TIP} ({reason})"))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let engine = AppState::global(cx).engine.clone();
                engine.update(cx, |engine, cx| engine.reload_processor(key, cx));
            })
            .child(CRASHED)
            .into_any_element(),
    )
}

/// Adds the sandbox choices of `key`, for a plugin this platform can sandbox.
pub(crate) fn sandbox_items(
    menu: PopupMenu,
    key: ProcessorKey,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let app = AppState::global(cx);
    let Some(config) = app.project.read(cx).project().processor(key) else {
        return menu;
    };
    let registry = app.engine.read(cx).processors().registry();
    if !registry
        .get(&config.processor)
        .is_some_and(|factory| factory.can_sandbox())
    {
        return menu;
    }
    let current = config.sandbox;
    let follow = if registry.sandbox_default() {
        FOLLOW_ON
    } else {
        FOLLOW_OFF
    };
    menu.submenu(MENU, window, cx, move |menu, _, _| {
        [(follow, None), (ON, Some(true)), (OFF, Some(false))]
            .into_iter()
            .fold(menu, |menu, (label, sandbox)| {
                menu.item(
                    PopupMenuItem::new(label)
                        .checked(sandbox == current)
                        .on_click(move |_, _, cx| choose(key, sandbox, cx)),
                )
            })
    })
}

fn choose(target: ProcessorKey, sandbox: Option<bool>, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    let edit = Edit::SetProcessorSandbox { target, sandbox };
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        tracing::warn!(%error, "sandbox choice not applied");
    }
}
