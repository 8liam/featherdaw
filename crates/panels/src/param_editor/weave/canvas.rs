//! The graph: threads and cables behind the nodes, and a layer over them
//! that hears the mouse.

use gpui::{
    AnyElement, Bounds, Context, DispatchPhase, HitboxBehavior, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    PathBuilder, Pixels, Point, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    canvas, div, fill, point, prelude::FluentBuilder as _, px, size,
};
use studio_plugin::chain::config::{CABLE_GAIN_MAX_DB, CABLE_GAIN_MIN_DB, NODE_POSITION_MAX};
use studio_plugin::chain::{Chain, NodeKind, Port};
use studio_ui::ThemeColors;

use super::super::types::ParamEditor;
use super::config::*;
use super::edits::{connect, disconnect, edit_chain, open_node, remove_node};
use super::geometry::{GRAPH_SIZE, Graph, Shape, curve, opens};
use super::types::{At, Drag, Hit, Selected};

/// The color of a kind of signal.
fn signal(port: Port, colors: ThemeColors) -> Hsla {
    match port {
        Port::Audio => colors.accent,
        Port::Sidechain => colors.meter_mid,
        Port::Notes => colors.note,
    }
}

fn port_name(port: Port) -> &'static str {
    match port {
        Port::Audio => AUDIO_PORT,
        Port::Sidechain => SIDECHAIN_PORT,
        Port::Notes => NOTES_PORT,
    }
}

impl ParamEditor {
    /// The scrolling graph. `title` names each node.
    pub(super) fn weave_graph(
        &self,
        chain: &Chain,
        graph: Graph,
        titles: Vec<SharedString>,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.weave.selected;
        let nodes: Vec<AnyElement> = chain
            .nodes
            .iter()
            .zip(&graph.shapes)
            .zip(titles)
            .map(|((node, shape), title)| {
                let chosen = selected == Selected::Node(node.id);
                node_box(&node.kind, shape, title, chosen, colors)
            })
            .collect();
        let behind = graph.clone();
        let cables = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                threads(bounds, colors, window);
                for wire in &behind.wires {
                    let chosen = selected == Selected::Cable(wire.ends);
                    let share = (wire.gain_db - CABLE_GAIN_MIN_DB)
                        / (CABLE_GAIN_MAX_DB - CABLE_GAIN_MIN_DB);
                    let extra = if chosen { CABLE_SELECTED_WIDTH } else { 0.0 };
                    let color = if chosen {
                        colors.text
                    } else {
                        signal(wire.ends.from_port, colors)
                    };
                    let width = CABLE_WIDTH + CABLE_GAIN_WIDTH * share + extra;
                    stroke(bounds, &wire.points, width, color, window);
                }
            },
        )
        .size_full();
        let [width, height] = GRAPH_SIZE;
        div()
            .id(GRAPH_SCROLL_ID)
            .w_full()
            .h(px(GRAPH_HEIGHT))
            .overflow_scroll()
            .rounded(px(NODE_CORNER))
            .border_1()
            .border_color(colors.border)
            .bg(colors.background)
            .child(
                div()
                    .id(GRAPH_ID)
                    .debug_selector(|| GRAPH_ID.to_owned())
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .child(div().absolute().top_0().left_0().size_full().child(cables))
                    .children(nodes)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .child(self.weave_mouse(graph, colors, cx)),
                    ),
            )
            .into_any_element()
    }

    /// The layer that hears the mouse and draws a cable under drag.
    fn weave_mouse(
        &self,
        graph: Graph,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let editor = cx.entity().downgrade();
        let drag = self.weave.drag;
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if let Some(Drag::Cable { from, at }) = drag
                    && let Some(fixed) = graph.socket(from)
                {
                    let points = if from.output {
                        curve(fixed, at)
                    } else {
                        curve(at, fixed)
                    };
                    let color = signal(from.port, colors);
                    stroke(bounds, &points, CABLE_GAIN_WIDTH, color, window);
                }
                let place = move |position: Point<Pixels>| -> At {
                    let at = position - bounds.origin;
                    [f32::from(at.x), f32::from(at.y)]
                };
                let (press, motion, release) = (editor.clone(), editor.clone(), editor);
                let pressed = graph.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered_at(event.position, window)
                    {
                        cx.stop_propagation();
                        let _ = press.update(cx, |this, cx| {
                            this.press_graph(&pressed, place(event.position), event, window, cx);
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = motion.update(cx, |this, cx| {
                            this.drag_graph(place(event.position), cx);
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = release.update(cx, |this, cx| {
                            this.drop_graph(&graph, place(event.position), cx);
                        });
                    }
                });
            },
        )
        .size_full()
    }

    /// Alt-click removes what is under the pointer and a double-click opens
    /// a plugin. A plain press selects, and holds a node or a new cable.
    fn press_graph(
        &mut self,
        graph: &Graph,
        at: At,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = self.key;
        let hit = graph.hit(at);
        self.weave.drag = None;
        cx.notify();
        match hit {
            Some(Hit::Node(node)) if event.modifiers.alt => remove_node(key, node, cx),
            Some(Hit::Cable(ends)) if event.modifiers.alt => disconnect(key, ends, cx),
            Some(Hit::Node(node)) if event.click_count == 2 => {
                let chain = self.weave_chain(cx);
                let plugin = chain
                    .as_ref()
                    .and_then(|chain| chain.node(node))
                    .filter(|node| opens(&node.kind));
                if let Some(plugin) = plugin {
                    let title = self.node_title(plugin, cx);
                    open_node(key, node, title, window, cx);
                }
            }
            Some(Hit::Socket(from)) => self.weave.drag = Some(Drag::Cable { from, at }),
            Some(Hit::Node(id)) => {
                if let Some(shape) = graph.shape(id) {
                    let grab = [at[0] - shape.at[0], at[1] - shape.at[1]];
                    let at = shape.at;
                    self.weave.drag = Some(Drag::Node { id, grab, at });
                }
                self.select_weave(Selected::Node(id), cx);
            }
            Some(Hit::Cable(ends)) => self.select_weave(Selected::Cable(ends), cx),
            None => self.select_weave(Selected::Nothing, cx),
        }
    }

    fn drag_graph(&mut self, pointer: At, cx: &mut Context<Self>) {
        match &mut self.weave.drag {
            Some(Drag::Node { grab, at, .. }) => {
                *at = [0, 1].map(|axis| {
                    (pointer[axis] - grab[axis])
                        .round()
                        .clamp(0.0, NODE_POSITION_MAX[axis])
                });
            }
            Some(Drag::Cable { at, .. }) => *at = pointer,
            None => return,
        }
        cx.notify();
    }

    fn drop_graph(&mut self, graph: &Graph, pointer: At, cx: &mut Context<Self>) {
        let Some(drag) = self.weave.drag.take() else {
            return;
        };
        cx.notify();
        let key = self.key;
        match drag {
            Drag::Node { id, at, .. } => {
                edit_chain(key, MOVE_NODE_EDIT, cx, |chain| chain.place(id, at));
            }
            Drag::Cable { from, .. } => {
                let Some(ends) = graph.drop(from, pointer) else {
                    return;
                };
                // A cable that is there already keeps its gain.
                let there = graph.wires.iter().any(|wire| wire.ends == ends);
                if there || connect(key, ends, 0.0, CONNECT_EDIT, cx).is_some() {
                    self.select_weave(Selected::Cable(ends), cx);
                }
            }
        }
    }
}

/// Upright lines behind the graph, like the warp of a loom.
fn threads(bounds: Bounds<Pixels>, colors: ThemeColors, window: &mut Window) {
    let color = colors.border.opacity(THREAD_ALPHA);
    let count = (f32::from(bounds.size.width) / THREAD_STEP) as usize;
    for thread in 1..=count {
        let corner = bounds.origin + point(px(thread as f32 * THREAD_STEP), px(0.0));
        let line = Bounds::new(corner, size(px(THREAD_WIDTH), bounds.size.height));
        window.paint_quad(fill(line, color));
    }
}

fn stroke(bounds: Bounds<Pixels>, points: &[At], width: f32, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(width));
    for (index, [x, y]) in points.iter().enumerate() {
        let at = bounds.origin + point(px(*x), px(*y));
        if index == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn node_box(
    kind: &NodeKind,
    shape: &Shape,
    title: SharedString,
    chosen: bool,
    colors: ThemeColors,
) -> AnyElement {
    let running = !matches!(kind, NodeKind::Plugin { enabled: false, .. });
    let stripe = match kind {
        NodeKind::Plugin { .. } if running => colors.led_on,
        NodeKind::Plugin { .. } => colors.led_off,
        NodeKind::Keys { .. } => colors.note,
        NodeKind::Input | NodeKind::Output => colors.border,
    };
    let rows = shape.inputs.len().max(shape.outputs.len());
    let name = |port: Option<&Port>| port.map_or("", |port| port_name(*port));
    let labels = (0..rows).map(|row| {
        div()
            .flex()
            .justify_between()
            .h(px(PORT_ROW))
            .px(px(NODE_PADDING))
            .text_xs()
            .text_color(colors.text_muted)
            .child(name(shape.inputs.get(row)))
            .child(name(shape.outputs.get(row)))
    });
    let square = |port: Port, output: bool| {
        let [x, y] = shape.port(port, output)?;
        Some(
            div()
                .absolute()
                .left(px(x - shape.at[0] - PORT_SIZE / 2.0))
                .top(px(y - shape.at[1] - PORT_SIZE / 2.0))
                .size(px(PORT_SIZE))
                .border_1()
                .border_color(colors.background)
                .bg(signal(port, colors)),
        )
    };
    let ports: Vec<_> = shape
        .inputs
        .iter()
        .filter_map(|port| square(*port, false))
        .chain(shape.outputs.iter().filter_map(|port| square(*port, true)))
        .collect();
    div()
        .absolute()
        .left(px(shape.at[0]))
        .top(px(shape.at[1]))
        .w(px(NODE_WIDTH))
        .h(px(shape.height()))
        .child(
            div()
                .size_full()
                .rounded(px(NODE_CORNER))
                .border_1()
                .border_color(if chosen { colors.accent } else { colors.border })
                .bg(colors.panel)
                .overflow_hidden()
                .when(!running, |node| node.opacity(BYPASSED_ALPHA))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(NODE_TITLE))
                        .child(div().h_full().w(px(NODE_STRIPE)).bg(stripe))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(NODE_PADDING))
                                .truncate()
                                .text_sm()
                                .text_color(colors.text)
                                .child(title),
                        ),
                )
                .children(labels),
        )
        .children(ports)
        .into_any_element()
}
