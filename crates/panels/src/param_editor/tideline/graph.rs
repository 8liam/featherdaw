//! The graph element: layout of the nodes and labels over the painted
//! curves, and the gestures that move bands.

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, HitboxBehavior, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, Point, ScrollEvent, Styled as _, WeakEntity, Window, canvas, div, px,
};
use std::borrow::Cow;
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::EqualizerReadout;
use studio_plugin::ParamId;
use studio_plugin::builtin::tideline_view::{
    self as view, BANDS, BandView, Dynamics, FREQ_RANGE, Field, GAIN_RANGE, Q_RANGE,
};
use studio_state::AppState;
use studio_ui::{ThemeColors, TooltipExt as _};

use super::config::*;
use super::paint::{Curves, paint};
use crate::param_editor::layout_view::{apply, hint, set};
use crate::param_editor::types::ParamEditor;

/// A node being dragged. The project gets its values when it is let go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drag {
    band: usize,
    /// Pointer position at the press.
    from: Point<Pixels>,
    /// The band at the press.
    start: BandView,
    freq: f64,
    /// Gain, or Q for a shape without a gain.
    height: f64,
    moved: bool,
}

impl Drag {
    fn height_field(&self) -> Field {
        if self.start.shape.has_gain() {
            Field::Gain
        } else {
            Field::Q
        }
    }

    /// The two parameters the drag holds.
    fn values(&self) -> [(ParamId, f64); 2] {
        [
            (view::param_id(self.band, Field::Frequency), self.freq),
            (view::param_id(self.band, self.height_field()), self.height),
        ]
    }

    /// The dragged value of a parameter, if the drag holds it.
    pub(super) fn value(&self, id: ParamId) -> Option<f64> {
        self.values()
            .into_iter()
            .find(|(held, _)| *held == id)
            .map(|(_, value)| value)
    }

    fn new(band: usize, start: BandView, from: Point<Pixels>) -> Self {
        let height = if start.shape.has_gain() {
            start.gain
        } else {
            start.q
        };
        Self {
            band,
            from,
            start,
            freq: start.freq,
            height,
            moved: false,
        }
    }

    /// Follows the pointer to `to`, keeping the offset of the press.
    fn follow(&mut self, to: Point<Pixels>, bounds: Bounds<Pixels>) {
        let across = f64::from((to.x - self.from.x) / bounds.size.width);
        let up = f64::from((self.from.y - to.y) / bounds.size.height);
        let x = view::freq_to_x(self.start.freq) + across;
        self.freq = view::x_to_freq(x).clamp(FREQ_RANGE.0, FREQ_RANGE.1);
        self.height = if self.start.shape.has_gain() {
            let y = view::gain_to_y(self.start.gain) + up;
            view::y_to_gain(y).clamp(GAIN_RANGE.0, GAIN_RANGE.1)
        } else {
            scaled_q(self.start.q, up * DRAG_Q_OCTAVES)
        };
        self.moved = true;
    }
}

fn scaled_q(q: f64, octaves: f64) -> f64 {
    (q * octaves.exp2()).clamp(Q_RANGE.0, Q_RANGE.1)
}

/// Centre of a band's node, 0 to 1 from the bottom left.
pub(super) fn node(band: &BandView) -> [f32; 2] {
    [
        view::freq_to_x(band.freq) as f32,
        view::gain_to_y(band.gain) as f32,
    ]
}

/// The band whose node is under `position`. The selected one wins where
/// nodes overlap.
fn grabbed(
    bands: &[BandView; BANDS],
    selected: usize,
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
) -> Option<usize> {
    let distance = |band: &BandView| {
        let [x, y] = node(band);
        let dx = f32::from(position.x - bounds.origin.x - bounds.size.width * x);
        let dy = f32::from(position.y - bounds.origin.y - bounds.size.height * (1.0 - y));
        dx.hypot(dy)
    };
    if distance(&bands[selected]) <= GRAB_RADIUS {
        return Some(selected);
    }
    bands
        .iter()
        .map(distance)
        .enumerate()
        .filter(|(_, distance)| *distance <= GRAB_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(band, _)| band)
}

impl ParamEditor {
    pub(super) fn tideline_graph(
        &self,
        bands: [BandView; BANDS],
        live: &EqualizerReadout,
        selected: usize,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let curves = Curves::new(&bands, live, selected, colors);
        let editor = cx.weak_entity();
        let key = self.key;
        let plot = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                paint(&curves, bounds, window);
                let down = editor.clone();
                let over = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && over.is_hovered(window) {
                        press(&down, key, &bands, selected, event, bounds, cx);
                    }
                });
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                        let steps = f32::from(event.delta.pixel_delta(px(1.0)).y);
                        if steps != 0.0 {
                            let octaves = f64::from(steps.signum()) * SCROLL_Q_OCTAVES;
                            let q = scaled_q(bands[selected].q, octaves);
                            set(key, view::param_id(selected, Field::Q), q, cx);
                        }
                        cx.stop_propagation();
                    }
                });
                watch_drag(&editor, key, bounds, window);
            },
        )
        .size_full();
        let nodes = bands
            .iter()
            .enumerate()
            .map(|(index, band)| node_element(index, band, index == selected, colors));
        div()
            .id(GRAPH_ID)
            .debug_selector(|| GRAPH_ID.to_owned())
            .relative()
            .w(px(GRAPH_WIDTH))
            .h(px(GRAPH_HEIGHT))
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(GRAPH_CORNER))
            .bg(colors.background)
            .tip(GRAPH_HINT)
            .child(plot)
            .children(labels(colors))
            .children(nodes)
            .into_any_element()
    }
}

/// Starts a drag, or resets or switches the band under the pointer.
fn press(
    editor: &WeakEntity<ParamEditor>,
    key: ProcessorKey,
    bands: &[BandView; BANDS],
    selected: usize,
    event: &MouseDownEvent,
    bounds: Bounds<Pixels>,
    cx: &mut App,
) {
    let Some(band) = grabbed(bands, selected, event.position, bounds) else {
        return;
    };
    cx.stop_propagation();
    let shown = bands[band];
    let reset = event.click_count == 2 || event.modifiers.alt;
    match event.button {
        MouseButton::Left if reset => {
            if shown.shape.has_gain() {
                set(key, view::param_id(band, Field::Gain), 0.0, cx);
            }
        }
        MouseButton::Right => {
            let on = if shown.on { 0.0 } else { 1.0 };
            set(key, view::param_id(band, Field::On), on, cx);
        }
        _ => {}
    }
    let drags = event.button == MouseButton::Left && !reset;
    // The editor only goes away with its window.
    let _ = editor.update(cx, |editor, cx| {
        editor.tideline.selected = band;
        editor.tideline.drag = drags.then(|| Drag::new(band, shown, event.position));
        cx.notify();
    });
}

/// Follows a drag anywhere in the window and commits it on release.
fn watch_drag(
    editor: &WeakEntity<ParamEditor>,
    key: ProcessorKey,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let moving = editor.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture || event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let drag = moving.update(cx, |editor, cx| {
            let drag = editor.tideline.drag.as_mut()?;
            drag.follow(event.position, bounds);
            cx.notify();
            Some(*drag)
        });
        if let Ok(Some(drag)) = drag {
            preview(key, &drag, cx);
        }
    });
    let ending = editor.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
            return;
        }
        let drag = ending.update(cx, |editor, cx| {
            cx.notify();
            editor.tideline.drag.take()
        });
        if let Ok(Some(drag)) = drag
            && drag.moved
        {
            commit(key, &drag, cx);
        }
    });
}

/// Moves the engine while a node is dragged and names the values.
fn preview(key: ProcessorKey, drag: &Drag, cx: &mut App) {
    let engine = AppState::global(cx).engine.clone();
    let values = drag.values();
    let shown = engine.update(cx, |engine, _| {
        for (id, value) in values {
            engine.set_processor_param(key, id, value);
        }
        engine
            .processors()
            .controller(key)
            .map(|controller| values.map(|(id, value)| controller.format_value(id, value)))
    });
    if let Some([freq, height]) = shown {
        let name = match drag.height_field() {
            Field::Q => "Q",
            _ => "gain",
        };
        hint(drag_hint(drag.band, &freq, name, &height), cx);
    }
}

fn commit(key: ProcessorKey, drag: &Drag, cx: &mut App) {
    let edits = drag
        .values()
        .into_iter()
        .map(|(param, value)| Edit::SetProcessorParam {
            target: key,
            param,
            value: Some(value),
        })
        .collect();
    apply(
        Edit::Batch {
            label: EditLabel(Cow::Borrowed(GRAPH_EDIT)),
            edits,
        },
        cx,
    );
}

/// The numbered buoy of a band.
fn node_element(index: usize, band: &BandView, selected: bool, colors: ThemeColors) -> AnyElement {
    let [x, y] = node(band);
    let color = band_color(index);
    let radius = NODE_SIZE / 2.0;
    let dynamic = band.dynamics != Dynamics::Off;
    div()
        .absolute()
        .left(px(GRAPH_WIDTH * x - radius))
        .top(px(GRAPH_HEIGHT * (1.0 - y) - radius))
        .size(px(NODE_SIZE))
        .flex()
        .items_center()
        .justify_center()
        // A dynamic band floats: a pill rather than a tile.
        .rounded(px(if dynamic { radius } else { GRAPH_CORNER }))
        .border_1()
        .border_color(if selected { colors.text } else { color })
        .bg(if selected { color } else { colors.panel })
        .text_color(if selected { colors.background } else { color })
        .text_xs()
        .opacity(if band.on { 1.0 } else { OFF_ALPHA })
        .child((index + 1).to_string())
        .into_any_element()
}

fn labels(colors: ThemeColors) -> Vec<AnyElement> {
    let label = |left: f32, top: f32, text: &'static str| {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .text_xs()
            .line_height(px(LABEL_HEIGHT))
            .text_color(colors.text_muted)
            .child(text)
            .into_any_element()
    };
    let bottom = GRAPH_HEIGHT - LABEL_HEIGHT - LABEL_INSET;
    let freqs = FREQ_LINES.iter().filter_map(|(freq, text)| {
        let x = GRAPH_WIDTH * view::freq_to_x(*freq) as f32;
        text.map(|text| label(x + LABEL_INSET, bottom, text))
    });
    let gains = GAIN_LINES.iter().map(|(gain, text)| {
        let y = GRAPH_HEIGHT * (1.0 - view::gain_to_y(*gain) as f32);
        label(LABEL_INSET, y - LABEL_HEIGHT, text)
    });
    freqs.chain(gains).collect()
}
