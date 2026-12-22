//! Changes to the chain, each one undo step.

use std::borrow::Cow;

use gpui::{App, SharedString, Window};
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::builtin::chain_of;
use studio_plugin::chain::{CableEnds, Chain, ChainError, MacroCurve, MacroLink, NodeId, NodeKind};
use studio_plugin::config::MIDI_KEY_MAX;
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};
use studio_state::AppState;

use super::super::layout_view::{apply, hint};
use super::super::types::ParamEditor;
use super::config::*;

/// Changes the chain of `key` through `change` and saves the result. A
/// refused change shows why and leaves the project alone.
pub(super) fn edit_chain<T>(
    key: ProcessorKey,
    label: &'static str,
    cx: &mut App,
    change: impl FnOnce(&mut Chain) -> Result<T, ChainError>,
) -> Option<T> {
    let project = AppState::global(cx).project.read(cx).project();
    let mut config = project.processor(key)?.clone();
    let mut chain = chain_of(&config.processor, &config.state)?;
    let done = match change(&mut chain) {
        Ok(done) => done,
        Err(error) => {
            hint(error.to_string(), cx);
            return None;
        }
    };
    let chain = Some(Box::new(chain));
    if config.state.chain != chain {
        config.state.chain = chain;
        apply(
            Edit::Batch {
                label: EditLabel(Cow::Borrowed(label)),
                edits: vec![Edit::SetProcessor {
                    target: key,
                    config,
                }],
            },
            cx,
        );
    }
    Some(done)
}

pub(super) fn add_plugin(
    key: ProcessorKey,
    processor: ProcessorId,
    cx: &mut App,
) -> Option<NodeId> {
    edit_chain(key, ADD_NODE_EDIT, cx, |chain| {
        let at = chain.open_place();
        chain.add_plugin(ProcessorConfig::new(processor), at)
    })
}

/// Adds a key filter that passes every key.
pub(super) fn add_keys(key: ProcessorKey, cx: &mut App) -> Option<NodeId> {
    edit_chain(key, ADD_NODE_EDIT, cx, |chain| {
        let id = chain.free_id();
        let kind = NodeKind::Keys {
            low: 0,
            high: MIDI_KEY_MAX,
            transpose: 0,
        };
        let at = chain.open_place();
        chain.insert(id, kind, at).map(|()| id)
    })
}

pub(super) fn remove_node(key: ProcessorKey, node: NodeId, cx: &mut App) {
    edit_chain(key, REMOVE_NODE_EDIT, cx, |chain| chain.remove(node));
}

pub(super) fn connect(
    key: ProcessorKey,
    ends: CableEnds,
    gain_db: f32,
    label: &'static str,
    cx: &mut App,
) -> Option<()> {
    edit_chain(key, label, cx, |chain| chain.connect(ends, gain_db))
}

pub(super) fn disconnect(key: ProcessorKey, ends: CableEnds, cx: &mut App) {
    edit_chain(key, DISCONNECT_EDIT, cx, |chain| chain.disconnect(ends));
}

/// Opens the editor of a plugin in the chain. The chain a new processor
/// starts with is saved first, so the editor has something to change.
pub(super) fn open_node(
    key: ProcessorKey,
    node: NodeId,
    title: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    if edit_chain(key, OPEN_EDIT, cx, |_| Ok(())).is_some() {
        ParamEditor::open(key.with_node(node), title.to_string(), window, cx);
    }
}

/// Gives a parameter of a plugin in a chain to macro `knob`, from 0, over
/// its whole range. `key` names the plugin.
pub(in crate::param_editor) fn link_param(
    key: ProcessorKey,
    param: ParamId,
    knob: usize,
    cx: &mut App,
) {
    let Some(node) = key.node() else {
        return;
    };
    edit_chain(key.host(), MAP_EDIT, cx, |chain| {
        // A parameter that moves to another macro keeps its range.
        let (min, max, curve) = chain
            .link(node, param)
            .map_or((0.0, 1.0, MacroCurve::Linear), |old| {
                (old.min, old.max, old.curve)
            });
        chain.link_macro(MacroLink {
            knob: knob as u8,
            node,
            param,
            min,
            max,
            curve,
        })
    });
}

/// Frees a parameter of a plugin in a chain from its macro.
pub(in crate::param_editor) fn unlink_param(key: ProcessorKey, param: ParamId, cx: &mut App) {
    let Some(node) = key.node() else {
        return;
    };
    let freed = edit_chain(key.host(), UNMAP_EDIT, cx, |chain| {
        match chain.link(node, param).map(|link| usize::from(link.knob)) {
            Some(knob) => chain.unlink_macro(knob, node, param).map(|()| true),
            None => Ok(false),
        }
    });
    if freed == Some(false) {
        hint(NOT_LINKED.to_owned(), cx);
    }
}
