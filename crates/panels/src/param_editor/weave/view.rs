//! The rows of the graph editor: adding, the macros, the graph and what is
//! selected in it.

use std::rc::Rc;
use std::sync::Arc;

use gpui::component::input::{InputEvent, InputState};
use gpui::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyElement, App, AppContext as _, Context, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, Window, div, px,
};
use studio_core::ProcessorKey;
use studio_plugin::builtin::chain_of;
use studio_plugin::chain::{Chain, ChainNode, NodeId, NodeKind};
use studio_plugin::{ProcessorConfig, ProcessorKind, Registry};
use studio_state::AppState;
use studio_ui::{ThemeColors, TooltipExt as _};

use super::super::config::GAP;
use super::super::types::ParamEditor;
use super::config::*;
use super::edits::{add_keys, add_plugin, edit_chain};
use super::geometry::Graph;
use super::types::{Rename, Selected};
use crate::plugin_menu::{OnPick, add_processors, missing_name};

pub(super) fn registry(cx: &App) -> Arc<Registry> {
    let engine = AppState::global(cx).engine.read(cx);
    Arc::clone(engine.processors().registry())
}

impl ParamEditor {
    /// The graph editor, or nothing for other processors.
    pub(in crate::param_editor) fn weave_rows(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let chain = chain_of(&config.processor, &config.state)?;
        let registry = registry(cx);
        let graph = Graph::new(&chain, self.weave.drag, |node| {
            let processor = node.kind.processor().map(|config| &config.processor);
            processor
                .and_then(|processor| registry.get(processor))
                .is_some_and(|factory| factory.info().kind == ProcessorKind::Instrument)
        });
        let titles = chain
            .nodes
            .iter()
            .map(|node| self.node_title(node, cx))
            .collect();
        let bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(KNOB_GAP))
            .child(self.add_menu(registry, cx))
            .children(self.macro_buttons(&chain, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(bar)
                .child(self.weave_graph(&chain, graph, titles, colors, cx))
                .child(self.inspector(&chain, colors, cx))
                .into_any_element(),
        )
    }

    /// The chain as the project has it now.
    pub(super) fn weave_chain(&self, cx: &App) -> Option<Chain> {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(self.key)?;
        chain_of(&config.processor, &config.state)
    }

    /// The name on a node.
    pub(super) fn node_title(&self, node: &ChainNode, cx: &App) -> SharedString {
        match &node.kind {
            NodeKind::Input => INPUT_TITLE.into(),
            NodeKind::Output => OUTPUT_TITLE.into(),
            NodeKind::Keys { .. } => KEYS_TITLE.into(),
            NodeKind::Plugin { config, .. } => registry(cx)
                .get(&config.processor)
                .map_or_else(
                    || missing_name(&config.processor),
                    |factory| factory.info().name.clone(),
                )
                .into(),
        }
    }

    fn add_menu(&self, registry: Arc<Registry>, cx: &mut Context<Self>) -> AnyElement {
        let key = self.key;
        let editor = cx.entity().downgrade();
        studio_ui::button(ADD_ID)
            .small()
            .label(ADD)
            .tip(ADD_TOOLTIP)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                let keys = editor.clone();
                let menu = [
                    (ADD_INSTRUMENT, ProcessorKind::Instrument),
                    (ADD_EFFECT, ProcessorKind::Effect),
                ]
                .into_iter()
                .fold(menu, |menu, (label, kind)| {
                    let (registry, editor) = (Arc::clone(&registry), editor.clone());
                    menu.submenu(label, window, cx, move |menu, window, cx| {
                        plugins(menu, key, kind, &registry, editor.clone(), window, cx)
                    })
                });
                menu.item(PopupMenuItem::new(ADD_KEYS).on_click(move |_, _, cx| {
                    let added = add_keys(key, cx);
                    select_added(&keys, added, cx);
                }))
            })
            .into_any_element()
    }

    /// A button per macro: its number, and its name once it has one.
    fn macro_buttons(&self, chain: &Chain, cx: &mut Context<Self>) -> Vec<AnyElement> {
        chain
            .macro_names
            .iter()
            .enumerate()
            .map(|(knob, name)| {
                let label = format!("{} {name}", knob + 1);
                studio_ui::button((MACRO_ID, knob))
                    .small()
                    .label(SharedString::from(label.trim_end().to_owned()))
                    .selected(self.weave.selected == Selected::Macro(knob))
                    .tip(MACRO_TOOLTIP)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_macro(knob, window, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// Shows `selected` under the graph.
    pub(super) fn select_weave(&mut self, selected: Selected, cx: &mut Context<Self>) {
        self.save_macro_name(cx);
        self.weave.rename = None;
        self.weave.selected = selected;
        cx.notify();
    }

    pub(super) fn select_macro(
        &mut self,
        knob: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_weave(Selected::Macro(knob), cx);
        let known: SharedString = self
            .weave_chain(cx)
            .and_then(|chain| chain.macro_names.get(knob).cloned())
            .unwrap_or_default()
            .into();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(MACRO_NAME);
            input.set_value(known.clone(), window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.save_macro_name(cx);
            }
        });
        self.weave.rename = Some(Rename {
            knob,
            input,
            known,
            _subscription: subscription,
        });
    }

    /// Saves the macro name being typed, if it changed.
    fn save_macro_name(&mut self, cx: &mut Context<Self>) {
        let key = self.key;
        let Some(rename) = &mut self.weave.rename else {
            return;
        };
        let name = rename.input.read(cx).value();
        if name == rename.known {
            return;
        }
        rename.known = name.clone();
        let knob = rename.knob;
        edit_chain(key, NAME_EDIT, cx, |chain| chain.name_macro(knob, &name));
    }
}

fn plugins(
    menu: PopupMenu,
    key: ProcessorKey,
    kind: ProcessorKind,
    registry: &Registry,
    editor: WeakEntity<ParamEditor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let on_pick: OnPick = Rc::new(move |processor, _, _, cx| {
        let added = add_plugin(key, processor, cx);
        select_added(&editor, added, cx);
    });
    let menu = menu.scrollable(true).max_h(px(ADD_MENU_HEIGHT));
    add_processors(menu, registry, kind, on_pick, window, cx)
}

fn select_added(editor: &WeakEntity<ParamEditor>, added: Option<NodeId>, cx: &mut App) {
    if let Some(node) = added {
        let _ = editor.update(cx, |this, cx| this.select_weave(Selected::Node(node), cx));
    }
}
