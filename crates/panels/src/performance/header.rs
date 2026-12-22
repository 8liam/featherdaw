//! Launch grid controls for the floating panel title bar.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyView, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, px,
};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::{FlGlyph, FlIcon, TooltipExt as _, theme};

use super::config::*;
use super::edits::{set_quantize, toggle_power};
use super::types::Performance;

/// The on switch, launch grid and record button, shown in the title bar.
pub struct PerformanceHeader {
    _subscriptions: [Subscription; 2],
}

impl PerformanceHeader {
    /// Header controls that follow the project and what the engine launches.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, engine) = (app.project.clone(), app.engine.clone());
        Self {
            _subscriptions: [
                cx.subscribe(&project, |_, _, event, cx| {
                    if matches!(
                        event,
                        ProjectEvent::Loaded
                            | ProjectEvent::Changed(ChangeScope::Playlist | ChangeScope::All)
                    ) {
                        cx.notify();
                    }
                }),
                cx.observe(&engine, |_, _, cx| cx.notify()),
            ],
        }
    }
}

impl Performance {
    /// The title bar controls, for `FloatingPanel::set_header_controls`.
    pub fn header_controls(cx: &mut App) -> AnyView {
        cx.new(PerformanceHeader::new).into()
    }
}

impl Render for PerformanceHeader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let app = AppState::global(cx);
        let performance = &app.project.read(cx).project().performance;
        let (enabled, quantize) = (performance.enabled, performance.quantize);
        let recording = app.engine.read(cx).recording_launches();
        let label = QUANTIZE_LABELS
            .into_iter()
            .find_map(|(choice, label)| (choice == quantize).then_some(label))
            .unwrap_or_default();
        let power = Button::new("performance-power")
            .ghost()
            .xsmall()
            .h(px(HEADER_BUTTON_SIZE))
            .selected(enabled)
            .label(POWER)
            .tip(POWER_HINT)
            .on_click(|_, _, cx| toggle_power(cx));
        let grid = Button::new("performance-quantize")
            .ghost()
            .xsmall()
            .h(px(HEADER_BUTTON_SIZE))
            .label(label)
            .dropdown_caret(true)
            .tip(QUANTIZE_HINT)
            .dropdown_menu(move |menu, _, _| {
                QUANTIZE_LABELS
                    .into_iter()
                    .fold(menu, |menu, (choice, label)| {
                        menu.item(
                            PopupMenuItem::new(label)
                                .checked(choice == quantize)
                                .on_click(move |_, _, cx| set_quantize(choice, cx)),
                        )
                    })
            });
        let record = Button::new("performance-record")
            .ghost()
            .xsmall()
            .h(px(HEADER_BUTTON_SIZE))
            .selected(recording)
            .child(
                FlGlyph::new(FlIcon::Record)
                    .size(px(HEADER_GLYPH_SIZE))
                    .color(if recording {
                        colors.record
                    } else {
                        colors.text_muted
                    }),
            )
            .child(RECORD)
            .tip(RECORD_HINT)
            .on_click(move |_, _, cx| {
                let engine = AppState::global(cx).engine.clone();
                engine.update(cx, |bridge, cx| {
                    bridge.record_launches(!recording, cx);
                });
            });
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(
                div()
                    .debug_selector(|| "performance-power".into())
                    .child(power),
            )
            .child(grid)
            .child(record)
    }
}
