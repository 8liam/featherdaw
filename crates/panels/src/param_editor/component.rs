//! Knobs that preview on the engine while dragged and commit through undo.

use gpui::component::WindowExt as _;
use gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, px,
};
use studio_core::{AutomationTarget, Edit, ProcessorKey};
use studio_plugin::ParamDescriptor;
use studio_state::{AppState, ProjectEvent};
use studio_ui::{Knob, KnobSize, ThemeColors, theme};

use super::config::*;
use super::types::ParamEditor;
use crate::automation_menu::{CREATE_AUTOMATION, automation_action};

impl ParamEditor {
    /// Opens a dialog with the parameters of `key`.
    pub fn open(key: ProcessorKey, title: String, window: &mut Window, cx: &mut App) {
        let editor = cx.new(|cx| Self::new(key, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .w(px(WIDTH))
                .child(editor.clone())
        });
    }

    pub(crate) fn new(key: ProcessorKey, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, engine) = (app.project.clone(), app.engine.clone());
        Self {
            key,
            _subscriptions: [
                cx.subscribe(&project, |_, _, event, cx| {
                    if !matches!(event, ProjectEvent::Saved) {
                        cx.notify();
                    }
                }),
                // Instances, and so parameter lists, appear on the bridge's next tick.
                cx.observe(&engine, |_, _, cx| cx.notify()),
            ],
        }
    }
}

impl Render for ParamEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let app = AppState::global(cx);
        let key = self.key;
        let Some(config) = app.project.read(cx).project().processor(key) else {
            return message(REMOVED.to_owned(), colors);
        };
        let host = app.engine.read(cx).processors();
        let Some(controller) = host.controller(key) else {
            let text = host
                .error(key)
                .map_or_else(|| LOADING.to_owned(), ToString::to_string);
            return message(text, colors);
        };
        if controller.params().is_empty() {
            return message(NO_PARAMS.to_owned(), colors);
        }
        let cells = controller
            .params()
            .iter()
            .map(|param| {
                let value = config.state.param(param.id).unwrap_or(param.default);
                let text = controller.format_value(param.id, value);
                cell(key, param.clone(), value, text, colors)
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .children(cells)
            .into_any_element()
    }
}

fn message(text: String, colors: ThemeColors) -> gpui::AnyElement {
    div()
        .text_sm()
        .text_color(colors.text_muted)
        .child(text)
        .into_any_element()
}

fn cell(
    key: ProcessorKey,
    param: ParamDescriptor,
    value: f64,
    text: String,
    colors: ThemeColors,
) -> impl IntoElement {
    let id = param.id;
    let name = param.name.clone();
    let live = param.clone();
    let knob = Knob::new((PARAM_ID, id.0 as usize), param.to_normalized(value) as f32)
        .default_value(param.to_normalized(param.default) as f32)
        .size(KnobSize::Large)
        .label(name.to_string().into())
        .context_action(automation_action(
            CREATE_AUTOMATION,
            AutomationTarget::Processor {
                owner: key,
                param: id,
            },
        ))
        .on_change(move |position, _, cx| {
            let value = live.from_normalized(f64::from(position));
            let engine = AppState::global(cx).engine.clone();
            let shown = engine.update(cx, |engine, _| {
                engine.set_processor_param(key, id, value);
                engine
                    .processors()
                    .controller(key)
                    .map(|controller| controller.format_value(id, value))
            });
            if let Some(shown) = shown {
                hint(format!("{} {shown}", live.name), cx);
            }
        })
        .on_commit(move |position, _, cx| {
            let value = param.from_normalized(f64::from(position));
            apply(
                Edit::SetProcessorParam {
                    target: key,
                    param: id,
                    value: Some(value),
                },
                cx,
            );
        });
    div()
        .w(px(CELL_WIDTH))
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .child(knob)
        .child(div().text_xs().truncate().child(name.to_string()))
        .child(
            div()
                .text_xs()
                .truncate()
                .text_color(colors.text_muted)
                .child(text),
        )
}

fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}

fn apply(edit: Edit, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        hint(error.to_string(), cx);
    }
}
