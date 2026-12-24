//! Graph editor: per-step note, velocity, pan, release, modulation, fine
//! pitch or shift bars under the selected channel. Drag draws, Ctrl+drag scales every bar,
//! right-drag draws a straight ramp and Alt+click resets a bar.

use std::collections::BTreeMap;
use std::rc::Rc;
use studio_ui::TooltipExt as _;

use gpui::{
    AnyElement, AppContext as _, Bounds, Context, DispatchPhase, HitboxBehavior,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Point, Render, Styled as _, Window, canvas, div,
    fill, point, px, size,
};
use studio_core::config::{DEFAULT_NOTE_FINE_PITCH, DEFAULT_NOTE_MOD, DEFAULT_NOTE_RELEASE};
use studio_core::time::ticks_per_step;
use studio_core::{
    ChannelId, Edit, Glide, MIDI_KEY_MAX, NOTE_FINE_PITCH_MAX, Note, PatternId, Tick,
};
use studio_state::AppState;
use studio_state::steps::{plain_lane, step_cell, step_shift};
use studio_ui::{ThemeColors, theme};

use super::config::*;
use super::step_grid::StepGrid;
use super::types::{ChannelRack, GraphTarget, apply, batch, root_key};

/// One plain step the graph editor can change.
#[derive(Debug, Clone)]
struct GraphStep {
    step: u32,
    note: Note,
}

/// What the current drag does.
#[derive(Debug, Clone)]
enum Drag {
    /// Sets the bar under the pointer.
    Draw,
    /// Scales every bar by how far the pointer moved from `origin`.
    Scale {
        origin: Pixels,
        base: Vec<(u32, f32)>,
    },
    /// Draws a straight line of bars from the press to the pointer.
    Ramp { from: (u32, f32) },
}

/// The lane view. It keeps unsaved drag values until the mouse is released.
pub(super) struct GraphLane {
    channel: Option<ChannelId>,
    pattern: Option<PatternId>,
    target: GraphTarget,
    steps: u32,
    /// The channel's root key, the middle of the note lane.
    root: u8,
    lane: Rc<[GraphStep]>,
    /// Values set by the current drag, by step.
    pending: BTreeMap<u32, f32>,
    drag: Option<Drag>,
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
            root: studio_core::DEFAULT_ROOT_KEY,
            lane: Rc::from([]),
            pending: BTreeMap::new(),
            drag: None,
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
        let lane = if plain_lane(notes) {
            notes
                .iter()
                .filter_map(|note| {
                    step_cell(note).map(|step| GraphStep {
                        step,
                        note: note.clone(),
                    })
                })
                .collect()
        } else {
            Rc::from([])
        };
        if self.channel != Some(channel) || self.pattern != Some(pattern) {
            self.pending.clear();
            self.drag = None;
        }
        self.channel = Some(channel);
        self.pattern = Some(pattern);
        self.target = target;
        self.steps = steps;
        self.root = root;
        self.lane = lane;
    }

    /// The bar height of `note` for `target`; the note lane is centred on
    /// `root`.
    fn value(target: GraphTarget, note: &Note, root: u8) -> f32 {
        match target {
            GraphTarget::Note => {
                ((f32::from(note.key) - f32::from(root)) / GRAPH_NOTE_RANGE).clamp(-1.0, 1.0)
            }
            GraphTarget::Shift => step_shift(note) as f32 / ticks_per_step().0.max(1) as f32,
            GraphTarget::Velocity => note.velocity,
            GraphTarget::Pan => note.pan,
            GraphTarget::Release => note.expr.release,
            GraphTarget::ModX => note.expr.mod_x,
            GraphTarget::ModY => note.expr.mod_y,
            GraphTarget::FinePitch => note.expr.fine_pitch / NOTE_FINE_PITCH_MAX,
            GraphTarget::Slide => f32::from(u8::from(note.expr.glide == Glide::Slide)),
            GraphTarget::Accent => f32::from(u8::from(note.expr.accent)),
        }
    }

    fn reset_value(target: GraphTarget) -> f32 {
        match target {
            GraphTarget::Note | GraphTarget::Shift | GraphTarget::Slide | GraphTarget::Accent => {
                0.0
            }
            GraphTarget::Velocity => STEP_VELOCITY,
            GraphTarget::Pan => GRAPH_DEFAULT_PAN,
            GraphTarget::Release => DEFAULT_NOTE_RELEASE,
            GraphTarget::ModX | GraphTarget::ModY => DEFAULT_NOTE_MOD,
            GraphTarget::FinePitch => DEFAULT_NOTE_FINE_PITCH,
        }
    }

    /// Writes `value`, clamped to the target's range, into `note`. A shift
    /// keeps the note inside its step.
    fn write(target: GraphTarget, note: &mut Note, value: f32, root: u8) {
        let unit = value.clamp(0.0, 1.0);
        match target {
            GraphTarget::Note => {
                let offset = (value.clamp(-1.0, 1.0) * GRAPH_NOTE_RANGE).round();
                note.key = (f32::from(root) + offset).clamp(0.0, f32::from(MIDI_KEY_MAX)) as u8;
            }
            GraphTarget::Shift => {
                let step = ticks_per_step().0.max(1);
                let shift = (unit * (step - 1) as f32).round() as u64;
                note.start = Tick(note.start.0 - step_shift(note) + shift);
            }
            GraphTarget::Velocity => note.velocity = unit,
            GraphTarget::Pan => note.pan = value.clamp(-1.0, 1.0),
            GraphTarget::Release => note.expr.release = unit,
            GraphTarget::ModX => note.expr.mod_x = unit,
            GraphTarget::ModY => note.expr.mod_y = unit,
            GraphTarget::FinePitch => {
                note.expr.fine_pitch = value.clamp(-1.0, 1.0) * NOTE_FINE_PITCH_MAX;
            }
            GraphTarget::Slide => {
                note.expr.glide = if unit >= GRAPH_TOGGLE_ON {
                    Glide::Slide
                } else {
                    Glide::Off
                };
            }
            GraphTarget::Accent => note.expr.accent = unit >= GRAPH_TOGGLE_ON,
        }
    }

    /// The value a pointer height stands for: velocity from the bottom, pan
    /// from the middle.
    fn value_at(target: GraphTarget, y: Pixels, bounds: Bounds<Pixels>) -> f32 {
        let height = f32::from(bounds.size.height).max(1.0);
        let from_top = (f32::from(y - bounds.origin.y) / height).clamp(0.0, 1.0);
        if target.bipolar() {
            1.0 - from_top * 2.0
        } else if target.toggle() {
            f32::from(u8::from(1.0 - from_top >= GRAPH_TOGGLE_ON))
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

    /// The shown value of every bar, pending drag values first.
    fn values(&self) -> Vec<(u32, f32)> {
        self.lane
            .iter()
            .map(|graph| {
                let value = self
                    .pending
                    .get(&graph.step)
                    .copied()
                    .unwrap_or_else(|| Self::value(self.target, &graph.note, self.root));
                (graph.step, value)
            })
            .collect()
    }

    /// Starts a drag at `step` with the pointer at `y` within `bounds`.
    fn begin(
        &mut self,
        drag: Drag,
        step: u32,
        y: Pixels,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.drag = Some(drag);
        self.drag_to(step, y, bounds, cx);
    }

    /// Updates the current drag for the pointer at `step` and `y`.
    fn drag_to(&mut self, step: u32, y: Pixels, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        let target = self.target;
        let value = Self::value_at(target, y, bounds);
        match self.drag.clone() {
            Some(Drag::Draw) => self.set_at(step, Some(value), cx),
            Some(Drag::Scale { origin, base }) => {
                let height = f32::from(bounds.size.height).max(1.0);
                let factor = scale_factor(f32::from(origin - y) / height);
                for (step, value) in base {
                    self.pending.insert(step, value * factor);
                }
                cx.notify();
            }
            Some(Drag::Ramp { from }) => {
                for (step, value) in ramp(from, (step, value)) {
                    self.set_at(step, Some(value), cx);
                }
            }
            None => {}
        }
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        let pending = std::mem::take(&mut self.pending);
        let (Some(pattern), Some(channel)) = (self.pattern, self.channel) else {
            return;
        };
        let notes = self
            .lane
            .iter()
            .filter_map(|graph| {
                let value = *pending.get(&graph.step)?;
                let mut note = graph.note.clone();
                Self::write(self.target, &mut note, value, self.root);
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
        let bars = self.values();
        let lane = cx.weak_entity();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let visible = bounds.intersect(&window.content_mask().bounds);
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
                    let ramp = event.button == MouseButton::Right;
                    if phase == DispatchPhase::Bubble
                        && (event.button == MouseButton::Left || ramp)
                        && hitbox.is_hovered_at(event.position, window)
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        let y = event.position.y;
                        let scale = event.modifiers.secondary(cx);
                        let alt = event.modifiers.alt && !ramp;
                        let _ = down.update(cx, |lane, cx| {
                            if alt {
                                lane.set_at(step, None, cx);
                                lane.commit(cx);
                                return;
                            }
                            let drag = if ramp {
                                Drag::Ramp {
                                    from: (step, GraphLane::value_at(target, y, bounds)),
                                }
                            } else if scale {
                                Drag::Scale {
                                    origin: y,
                                    base: lane.values(),
                                }
                            } else {
                                Drag::Draw
                            };
                            lane.begin(drag, step, y, bounds, cx);
                        });
                        cx.stop_propagation();
                    }
                });
                let drag = lane.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && matches!(
                            event.pressed_button,
                            Some(MouseButton::Left | MouseButton::Right)
                        )
                        && event.position.x >= visible.left()
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        let _ = drag.update(cx, |lane, cx| {
                            lane.drag_to(step, event.position.y, bounds, cx);
                        });
                    }
                });
                let up = lane.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && matches!(event.button, MouseButton::Left | MouseButton::Right)
                    {
                        let _ = up.update(cx, |lane, cx| {
                            if lane.drag.is_some() {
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
            .tip(GRAPH_HINT)
            .child(lane)
            .into_any_element()
    }
}

/// How much a Ctrl+drag scales every bar: twice as high a full lane height
/// up, to nothing a full lane height down.
fn scale_factor(lift: f32) -> f32 {
    (1.0 + lift).max(0.0)
}

/// The steps between `from` and `to`, both included, with values on the
/// straight line between theirs.
fn ramp(from: (u32, f32), to: (u32, f32)) -> Vec<(u32, f32)> {
    let (low, high) = if from.0 <= to.0 {
        (from, to)
    } else {
        (to, from)
    };
    let span = (high.0 - low.0).max(1) as f32;
    (low.0..=high.0)
        .map(|step| {
            let share = (step - low.0) as f32 / span;
            (step, low.1 + (high.1 - low.1) * share)
        })
        .collect()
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
    let middle = bounds.origin.y + height / 2.0;
    if target.bipolar() {
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.origin.x, middle),
                size(width * count as f32, px(LINE_WIDTH)),
            ),
            colors.border,
        ));
    }
    for &(step, value) in bars.iter().filter(|(step, _)| *step < count) {
        let x = bounds.origin.x + width * step as f32;
        let bar_width = width - px(STEP_GAP);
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
                size(bar_width, bar_height.max(px(LINE_WIDTH))),
            ),
            colors.step_on,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_runs_straight_between_its_ends_either_way() {
        let up = ramp((2, 0.0), (6, 1.0));
        assert_eq!(up.len(), 5);
        assert_eq!(up[2], (4, 0.5));
        assert_eq!(ramp((6, 1.0), (2, 0.0)), up);
        assert_eq!(ramp((3, 0.4), (3, 0.9)), vec![(3, 0.4)]);
    }

    #[test]
    fn scaling_doubles_at_a_full_lift_and_never_goes_negative() {
        assert_eq!(scale_factor(1.0), 2.0);
        assert_eq!(scale_factor(0.0), 1.0);
        assert_eq!(scale_factor(-3.0), 0.0);
    }

    #[test]
    fn fine_pitch_bars_span_the_largest_detune() {
        let mut note = Note {
            id: studio_core::NoteId(1),
            start: studio_core::Tick(0),
            length: studio_core::Tick(24),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: studio_core::NoteExpression::default(),
        };
        GraphLane::write(GraphTarget::FinePitch, &mut note, -0.5, 60);
        assert_eq!(note.expr.fine_pitch, -NOTE_FINE_PITCH_MAX / 2.0);
        assert_eq!(GraphLane::value(GraphTarget::FinePitch, &note, 60), -0.5);
    }

    fn step(at: u32) -> Note {
        Note {
            id: studio_core::NoteId(1),
            start: Tick(u64::from(at) * ticks_per_step().0),
            length: ticks_per_step(),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: studio_core::NoteExpression::default(),
        }
    }

    #[test]
    fn note_bars_pitch_a_step_around_the_root_and_keep_it_a_step() {
        let mut note = step(3);
        GraphLane::write(GraphTarget::Note, &mut note, 0.5, 60);
        assert_eq!(f32::from(note.key), 60.0 + GRAPH_NOTE_RANGE / 2.0);
        assert_eq!(GraphLane::value(GraphTarget::Note, &note, 60), 0.5);
        GraphLane::write(GraphTarget::Note, &mut note, -1.0, 10);
        assert_eq!(note.key, 0);
        assert_eq!(step_cell(&note), Some(3));
        assert!(plain_lane(&[step(1), note]));
    }

    #[test]
    fn shift_bars_move_a_step_inside_its_step_only() {
        let mut note = step(2);
        let step_ticks = ticks_per_step().0;
        GraphLane::write(GraphTarget::Shift, &mut note, 1.0, 60);
        assert_eq!(note.start.0, 3 * step_ticks - 1);
        assert_eq!(step_cell(&note), Some(2));
        GraphLane::write(GraphTarget::Shift, &mut note, 0.0, 60);
        assert_eq!(note.start.0, 2 * step_ticks);
        assert_eq!(GraphLane::value(GraphTarget::Shift, &note, 60), 0.0);
    }
}
