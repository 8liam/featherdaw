//! Graph editor: per-step velocity or pan bars under the selected channel.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::component::tooltip::Tooltip;
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, DispatchPhase, HitboxBehavior,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, fill, point, px, size,
};
use studio_core::config::{DEFAULT_NOTE_MOD, DEFAULT_NOTE_RELEASE};
use studio_core::{ChannelId, Edit, Note, PatternId};
use studio_state::AppState;
use studio_state::steps::{lane_key, plain_lane, step_index};
use studio_ui::{ThemeColors, theme};

use super::config::*;
use super::step_grid::StepGrid;
use super::types::{ChannelRack, GraphTarget, apply, batch, root_key};

/// One plain step the graph editor can change.
#[derive(Debug, Clone, Copy)]
struct GraphStep {
    step: u32,
    note: Note,
}

/// The lane view. It keeps unsaved drag values until the mouse is released.
pub(super) struct GraphLane {
    channel: Option<ChannelId>,
    pattern: Option<PatternId>,
    target: GraphTarget,
    steps: u32,
    lane: Rc<[GraphStep]>,
    /// Values set by the current drag, by step.
    pending: BTreeMap<u32, f32>,
    dragging: bool,
    /// What the lane was last synced from, so a rack render only notifies
    /// the lane when something it shows changed.
    synced: Option<SyncKey>,
}

/// Grid revision, pattern, channel, target and step count of the last sync.
type SyncKey = (u64, PatternId, ChannelId, GraphTarget, u32);

impl GraphLane {
    pub(super) fn new() -> Self {
        Self {
            channel: None,
            pattern: None,
            target: GraphTarget::default(),
            steps: 0,
            lane: Rc::from([]),
            pending: BTreeMap::new(),
            dragging: false,
            synced: None,
        }
    }

    /// Reads the plain steps of `channel` in `pattern`. A lane of piano roll
    /// notes has no steps to show.
    fn sync(
        &mut self,
        pattern: PatternId,
        channel: ChannelId,
        target: GraphTarget,
        steps: u32,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.read(cx).project();
        let root = project
            .channel(channel)
            .map_or(studio_core::DEFAULT_ROOT_KEY, |channel| {
                root_key(&channel.kind)
            });
        let notes = project
            .pattern(pattern)
            .and_then(|pattern| pattern.lane(channel))
            .map_or(&[][..], |lane| lane.notes.as_slice());
        let key = lane_key(notes, root);
        let lane = if plain_lane(notes, root) {
            notes
                .iter()
                .filter_map(|note| {
                    step_index(note, key).map(|step| GraphStep { step, note: *note })
                })
                .collect()
        } else {
            Rc::from([])
        };
        if self.channel != Some(channel) || self.pattern != Some(pattern) {
            self.pending.clear();
            self.dragging = false;
        }
        self.channel = Some(channel);
        self.pattern = Some(pattern);
        self.target = target;
        self.steps = steps;
        self.lane = lane;
    }

    fn value(target: GraphTarget, note: &Note) -> f32 {
        match target {
            GraphTarget::Velocity => note.velocity,
            GraphTarget::Pan => note.pan,
            GraphTarget::Release => note.expr.release,
            GraphTarget::ModX => note.expr.mod_x,
            GraphTarget::ModY => note.expr.mod_y,
        }
    }

    fn reset_value(target: GraphTarget) -> f32 {
        match target {
            GraphTarget::Velocity => STEP_VELOCITY,
            GraphTarget::Pan => GRAPH_DEFAULT_PAN,
            GraphTarget::Release => DEFAULT_NOTE_RELEASE,
            GraphTarget::ModX | GraphTarget::ModY => DEFAULT_NOTE_MOD,
        }
    }

    /// Writes `value`, clamped to the target's range, into `note`.
    fn write(target: GraphTarget, note: &mut Note, value: f32) {
        let unit = value.clamp(0.0, 1.0);
        match target {
            GraphTarget::Velocity => note.velocity = unit,
            GraphTarget::Pan => note.pan = value.clamp(-1.0, 1.0),
            GraphTarget::Release => note.expr.release = unit,
            GraphTarget::ModX => note.expr.mod_x = unit,
            GraphTarget::ModY => note.expr.mod_y = unit,
        }
    }

    /// The value a pointer height stands for: velocity from the bottom, pan
    /// from the middle.
    fn value_at(target: GraphTarget, y: Pixels, bounds: Bounds<Pixels>) -> f32 {
        let height = f32::from(bounds.size.height).max(1.0);
        let from_top = (f32::from(y - bounds.origin.y) / height).clamp(0.0, 1.0);
        if target.bipolar() {
            1.0 - from_top * 2.0
        } else {
            1.0 - from_top
        }
    }

    fn set_at(&mut self, step: u32, value: Option<f32>, cx: &mut Context<Self>) {
        if self.lane.iter().any(|graph| graph.step == step) {
            let value = value.unwrap_or_else(|| Self::reset_value(self.target));
            self.pending.insert(step, value);
            cx.notify();
        }
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.dragging = false;
        let pending = std::mem::take(&mut self.pending);
        let (Some(pattern), Some(channel)) = (self.pattern, self.channel) else {
            return;
        };
        let notes = self
            .lane
            .iter()
            .filter_map(|graph| {
                let value = *pending.get(&graph.step)?;
                let mut note = graph.note;
                Self::write(self.target, &mut note, value);
                (note != graph.note).then_some(note)
            })
            .collect::<Vec<_>>();
        if !notes.is_empty() {
            apply(
                batch(
                    GRAPH_EDIT,
                    vec![Edit::ReplaceNotes {
                        pattern,
                        channel,
                        notes,
                    }],
                ),
                cx,
            );
        }
        cx.notify();
    }
}

impl Render for GraphLane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let step_width = palette.sizes.step_width + px(STEP_GAP);
        let count = self.steps;
        let target = self.target;
        let bars = self
            .lane
            .iter()
            .map(|graph| {
                let value = self
                    .pending
                    .get(&graph.step)
                    .copied()
                    .unwrap_or_else(|| Self::value(target, &graph.note));
                (graph.step, value)
            })
            .collect::<Vec<_>>();
        let lane = cx.weak_entity();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                paint_bars(
                    &bars,
                    bounds,
                    count,
                    step_width,
                    target,
                    palette.colors,
                    window,
                );
                let down = lane.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered_at(event.position, window)
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        let value = (!event.modifiers.alt)
                            .then(|| GraphLane::value_at(target, event.position.y, bounds));
                        let _ = down.update(cx, |lane, cx| {
                            lane.dragging = !event.modifiers.alt;
                            lane.set_at(step, value, cx);
                            if event.modifiers.alt {
                                lane.commit(cx);
                            }
                        });
                        cx.stop_propagation();
                    }
                });
                let drag = lane.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && event.pressed_button == Some(MouseButton::Left)
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        let value = GraphLane::value_at(target, event.position.y, bounds);
                        let _ = drag.update(cx, |lane, cx| {
                            if lane.dragging {
                                lane.set_at(step, Some(value), cx);
                            }
                        });
                    }
                });
                let up = lane.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = up.update(cx, |lane, cx| {
                            if lane.dragging {
                                lane.commit(cx);
                            }
                        });
                    }
                });
            },
        )
        .size_full()
    }
}

impl ChannelRack {
    /// Shows or hides the graph editor (FL: Ctrl+K).
    pub(super) fn toggle_graph(&mut self, cx: &mut Context<Self>) {
        self.graph.visible = !self.graph.visible;
        cx.notify();
    }

    /// Shows the graph editor on `target`.
    pub(super) fn set_graph_target(&mut self, target: GraphTarget, cx: &mut Context<Self>) {
        self.graph.target = target;
        self.graph.visible = true;
        cx.notify();
    }

    /// The graph editor lane for `channel`, sized like its step grid.
    pub(super) fn graph_lane(
        &mut self,
        channel: ChannelId,
        steps: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lane = self
            .graph_lane
            .get_or_insert_with(|| cx.new(|_| GraphLane::new()))
            .clone();
        let (pattern, target) = (self.selection.0, self.graph.target);
        let key = (self.grid_revision, pattern, channel, target, steps);
        if lane.read(cx).synced != Some(key) {
            lane.update(cx, |lane, cx| {
                lane.sync(pattern, channel, target, steps, cx);
                lane.synced = Some(key);
                cx.notify();
            });
        }
        let palette = *theme(cx);
        div()
            .id("graph-editor")
            .debug_selector(|| "rack-graph".to_owned())
            .flex_none()
            .w(StepGrid::width(steps, palette.sizes.step_width))
            .h(px(GRAPH_HEIGHT))
            .mt(px(GAP))
            .tooltip(|window, cx| Tooltip::new(GRAPH_HINT).build(window, cx))
            .child(lane)
            .into_any_element()
    }
}

fn step_at(
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    count: u32,
    width: Pixels,
) -> Option<u32> {
    let x = f32::from(position.x - bounds.origin.x);
    if x < 0.0 {
        return None;
    }
    let step = (x / f32::from(width)) as u32;
    (step < count).then_some(step)
}

fn paint_bars(
    bars: &[(u32, f32)],
    bounds: Bounds<Pixels>,
    count: u32,
    width: Pixels,
    target: GraphTarget,
    colors: ThemeColors,
    window: &mut Window,
) {
    window.paint_quad(fill(bounds, colors.panel_header));
    let height = bounds.size.height;
    let inset = px(GRAPH_BAR_INSET);
    let middle = bounds.origin.y + height / 2.0;
    if target.bipolar() {
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.origin.x, middle),
                size(width * count as f32, px(STEP_BORDER)),
            ),
            colors.border,
        ));
    }
    for &(step, value) in bars.iter().filter(|(step, _)| *step < count) {
        let x = bounds.origin.x + width * step as f32 + inset;
        let bar_width = width - px(STEP_GAP) - inset * 2.0;
        let (top, bar_height) = if target.bipolar() {
            let bar = height / 2.0 * value.clamp(-1.0, 1.0).abs();
            let top = if value >= 0.0 { middle - bar } else { middle };
            (top, bar)
        } else {
            let bar = height * value.clamp(0.0, 1.0);
            (bounds.origin.y + height - bar, bar)
        };
        window.paint_quad(fill(
            Bounds::new(
                point(x, top),
                size(bar_width, bar_height.max(px(STEP_BORDER))),
            ),
            colors.step_on,
        ));
    }
}
