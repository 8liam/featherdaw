//! Plugins dialog view.

use gpui::component::Sizable as _;
use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::component::checkbox::Checkbox;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_host_common::{PluginFormat, PluginKind};
use studio_hosting::Sandbox;
use studio_state::AppState;
use studio_ui::{ThemeColors, TooltipExt as _, theme};

use super::config::*;
use super::types::PluginsView;
use crate::plugins::{PluginLibrary, set_sandbox_default};

/// Opens the dialog in `window`.
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let library = PluginLibrary::global(cx);
    let engine = AppState::global(cx).engine.clone();
    let view = cx.new(|cx| PluginsView {
        _subscriptions: [
            cx.observe(&library, |_, _, cx| cx.notify()),
            // The sandbox default lives in the engine's registry.
            cx.observe(&engine, |_, _, cx| cx.notify()),
        ],
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(TITLE).w(px(WIDTH)).child(view.clone())
    });
}

fn row(
    name: String,
    vendor: String,
    category: String,
    kind: &'static str,
    colors: ThemeColors,
) -> AnyElement {
    div()
        .flex()
        .gap_2()
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(
            div()
                .w(px(VENDOR_WIDTH))
                .flex_none()
                .truncate()
                .text_color(colors.text_muted)
                .child(vendor),
        )
        .child(
            div()
                .w(px(CATEGORY_WIDTH))
                .flex_none()
                .truncate()
                .text_color(colors.text_muted)
                .child(category),
        )
        .child(
            div()
                .w(px(KIND_WIDTH))
                .flex_none()
                .text_color(colors.text_muted)
                .child(kind),
        )
        .into_any_element()
}

fn heading(text: String, colors: ThemeColors) -> AnyElement {
    div()
        .pt_2()
        .text_color(colors.accent)
        .child(text)
        .into_any_element()
}

impl Render for PluginsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let library = PluginLibrary::global(cx);
        let library = library.read(cx);
        let total = library.catalog.plugins().count();
        let status = if library.scanning {
            SCANNING.to_owned()
        } else {
            format!("{total} {FOUND}")
        };
        let mut sections: Vec<AnyElement> = Vec::new();
        for format in PluginFormat::ALL {
            let mut plugins: Vec<_> = library
                .catalog
                .plugins()
                .filter(|plugin| plugin.format == format)
                .collect();
            if plugins.is_empty() {
                continue;
            }
            plugins.sort_by_key(|plugin| {
                (
                    plugin.vendor.to_lowercase(),
                    plugin.category.to_lowercase(),
                    plugin.name.to_lowercase(),
                )
            });
            sections.push(heading(
                format!("{} ({})", format.label(), plugins.len()),
                colors,
            ));
            sections.extend(plugins.into_iter().map(|plugin| {
                let vendor = if plugin.vendor.is_empty() {
                    UNKNOWN_VENDOR.to_owned()
                } else {
                    plugin.vendor.clone()
                };
                let kind = match plugin.kind {
                    PluginKind::Instrument => INSTRUMENT,
                    PluginKind::Effect => EFFECT,
                };
                row(
                    plugin.name.clone(),
                    vendor,
                    plugin.category.clone(),
                    kind,
                    colors,
                )
            }));
        }
        let failures: Vec<AnyElement> = library
            .catalog
            .failures()
            .map(|(entry, reason)| {
                div()
                    .text_color(colors.text_muted)
                    .child(format!("{}: {reason}", entry.path.display()))
                    .into_any_element()
            })
            .collect();
        if !failures.is_empty() {
            sections.push(heading(format!("{FAILED} ({})", failures.len()), colors));
            sections.extend(failures);
        }
        let library_entity = PluginLibrary::global(cx);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(status))
                    .children(Sandbox::SUPPORTED.then(|| {
                        let on = AppState::global(cx)
                            .engine
                            .read(cx)
                            .processors()
                            .registry()
                            .sandbox_default();
                        div().id("sandbox-tip").tip(SANDBOX_TIP).child(
                            Checkbox::new("sandbox-default")
                                .label(SANDBOX)
                                .checked(on)
                                .on_click(|on, _, cx| {
                                    if let Err(error) = set_sandbox_default(*on, cx) {
                                        tracing::warn!(%error, "sandbox default not saved");
                                    }
                                }),
                        )
                    }))
                    .child(
                        Button::new("rescan-plugins")
                            .small()
                            .label(RESCAN)
                            .on_click(move |_, _, cx| {
                                library_entity.update(cx, |library, cx| library.rescan(true, cx));
                            }),
                    ),
            )
            .child(
                div()
                    .id("plugin-list")
                    .h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(sections),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(FOLDERS_NOTE),
            )
    }
}
