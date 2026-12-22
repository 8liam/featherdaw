#![allow(clippy::panic, reason = "test")]

use std::borrow::Cow;

use gpui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, px};
use studio_core::{Edit, EditLabel, EffectSlot, MixerTrackIndex, ProcessorKey};
use studio_plugin::builtin::{COMPRESSOR_ID, SYNTH_ID, WEAVE_ID, chain_of};
use studio_plugin::chain::{CableEnds, Chain, MacroCurve, NodeId, Port};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};
use studio_state::AppState;

use super::super::types::ParamEditor;
use super::config::{GRAPH_ID, NODE_WIDTH};
use super::edits::{add_plugin, connect, link_param, unlink_param};
use super::geometry::{Graph, Shape, curve};
use super::types::{At, Hit, Selected, Socket};

const FIRST: NodeId = NodeId(2);

/// A demo project with a Weave on insert 1.
fn add_weave(cx: &mut TestAppContext) -> ProcessorKey {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let id = store.allocate_effect_slot_id();
            let slot = EffectSlot::new(id, ProcessorConfig::new(ProcessorId::new(WEAVE_ID)));
            store
                .apply(
                    Edit::Batch {
                        label: EditLabel(Cow::Borrowed("Add")),
                        edits: vec![Edit::AddEffect {
                            track: MixerTrackIndex(1),
                            slot,
                            index: 0,
                        }],
                    },
                    cx,
                )
                .unwrap();
            ProcessorKey::Effect(id)
        })
    })
}

fn chain(key: ProcessorKey, cx: &mut VisualTestContext) -> Chain {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(key).unwrap();
        chain_of(&config.processor, &config.state).unwrap()
    })
}

fn port(chain: &Chain, node: NodeId, port: Port, output: bool) -> At {
    Shape::new(chain.node(node).unwrap(), false)
        .port(port, output)
        .unwrap()
}

/// The window position of a place in the graph.
fn screen(at: At, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.run_until_parked();
    let origin = cx.debug_bounds(GRAPH_ID).unwrap().origin;
    Point::new(origin.x + px(at[0]), origin.y + px(at[1]))
}

fn drag(from: At, to: At, cx: &mut VisualTestContext) {
    let (from, to) = (screen(from, cx), screen(to, cx));
    let plain = Modifiers::default();
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
}

fn selected(editor: &Entity<ParamEditor>, cx: &mut VisualTestContext) -> Selected {
    editor.update(cx, |editor, _| editor.weave.selected)
}

#[gpui::test]
fn nodes_and_cables_are_edited_with_the_mouse(cx: &mut TestAppContext) {
    let key = add_weave(cx);
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    let added = cx.update(|_, cx| add_plugin(key, ProcessorId::new(COMPRESSOR_ID), cx));
    assert_eq!(added, Some(FIRST));
    let start = chain(key, cx);

    // From an output to an input, then backwards from an input onto a node.
    drag(
        port(&start, NodeId::INPUT, Port::Audio, true),
        port(&start, FIRST, Port::Audio, false),
        cx,
    );
    let into = CableEnds::audio(NodeId::INPUT, FIRST);
    assert_eq!(selected(&editor, cx), Selected::Cable(into));
    let [x, y] = start.node(FIRST).unwrap().at;
    let body = [x + NODE_WIDTH / 2.0, y + 8.0];
    drag(port(&start, NodeId::OUTPUT, Port::Audio, false), body, cx);
    let ends: Vec<CableEnds> = chain(key, cx).cables.iter().map(|c| c.ends).collect();
    let straight = CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT);
    assert_eq!(
        ends,
        [straight, into, CableEnds::audio(FIRST, NodeId::OUTPUT)]
    );

    drag(body, [body[0] + 30.0, body[1] + 60.0], cx);
    let moved = chain(key, cx);
    assert_eq!(moved.node(FIRST).unwrap().at, [x + 30.0, y + 60.0]);
    assert_eq!(selected(&editor, cx), Selected::Node(FIRST));

    // Alt-click removes a cable, then the node with the rest.
    let from = port(&moved, NodeId::INPUT, Port::Audio, true);
    let to = port(&moved, FIRST, Port::Audio, false);
    let points = curve(from, to);
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let middle = screen(points[points.len() / 2], cx);
    cx.simulate_click(middle, alt);
    assert_eq!(chain(key, cx).cables.len(), 2);
    let node = screen([body[0] + 30.0, body[1] + 60.0], cx);
    cx.simulate_click(node, alt);
    let left = chain(key, cx);
    assert_eq!((left.nodes.len(), left.cables.len()), (2, 1));

    // Each was one undo step.
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
    assert_eq!(chain(key, cx).nodes.len(), 3);
}

#[gpui::test]
fn parameters_inside_map_to_macros(cx: &mut TestAppContext) {
    let key = add_weave(cx);
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    let inner = key.with_node(FIRST);
    cx.update(|_, cx| {
        add_plugin(key, ProcessorId::new(COMPRESSOR_ID), cx);
        link_param(inner, ParamId(0), 2, cx);
    });
    let link = *chain(key, cx).link(FIRST, ParamId(0)).unwrap();
    assert_eq!((link.knob, link.min, link.max), (2, 0.0, 1.0));
    assert_eq!(link.curve, MacroCurve::Linear);

    // The macro shows its links and takes a name.
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| editor.select_macro(2, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            let input = editor.weave.rename.as_ref().unwrap().input.clone();
            input.update(cx, |input, cx| input.set_value("Squash", window, cx));
            // Leaving the macro saves what was typed.
            editor.select_weave(Selected::Nothing, cx);
        });
    });
    assert_eq!(chain(key, cx).macro_names[2], "Squash");

    cx.update(|_, cx| unlink_param(inner, ParamId(0), cx));
    assert!(chain(key, cx).links.is_empty());
}

#[gpui::test]
fn a_loop_is_refused(cx: &mut TestAppContext) {
    let key = add_weave(cx);
    let cx = cx.add_empty_window();
    let refused = cx.update(|_, cx| {
        add_plugin(key, ProcessorId::new(COMPRESSOR_ID), cx);
        add_plugin(key, ProcessorId::new(COMPRESSOR_ID), cx);
        let second = NodeId(3);
        connect(key, CableEnds::audio(FIRST, second), 0.0, "", cx).unwrap();
        connect(key, CableEnds::audio(second, FIRST), 0.0, "", cx)
    });
    assert_eq!(refused, None);
    assert_eq!(chain(key, cx).cables.len(), 2);
}

#[test]
fn presses_find_ports_before_nodes_and_nodes_before_cables() {
    let synth = ProcessorConfig::new(ProcessorId::new(SYNTH_ID));
    let chain = Chain::instrument(synth);
    let graph = Graph::new(&chain, None, |node| node.id == FIRST);
    let shape = graph.shape(FIRST).unwrap();
    // An instrument takes notes and no audio.
    assert_eq!(shape.inputs, [Port::Notes]);
    let notes = shape.port(Port::Notes, false).unwrap();
    let socket = Socket {
        node: FIRST,
        port: Port::Notes,
        output: false,
    };
    assert_eq!(graph.hit(notes), Some(Hit::Socket(socket)));
    let title = [shape.at[0] + NODE_WIDTH / 2.0, shape.at[1] + 8.0];
    assert_eq!(graph.hit(title), Some(Hit::Node(FIRST)));
    let wire = &graph.wires[0];
    let middle = wire.points[wire.points.len() / 2];
    assert_eq!(graph.hit(middle), Some(Hit::Cable(wire.ends)));
    // An audio cable has nowhere to go on an instrument.
    let audio = Socket {
        node: NodeId::INPUT,
        port: Port::Audio,
        output: true,
    };
    assert_eq!(graph.drop(audio, title), None);
}
