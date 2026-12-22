//! Slackline's own editor: the big curve of the picked slot with its live
//! playhead, and the bank of 36 slots under it.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder,
    Pixels, Point, Role, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill,
    point, px, size,
};
use studio_core::{Edit, ProcessorKey};
use studio_plugin::builtin::SLACKLINE_ID;
use studio_plugin::builtin::slackline::{
    Curve, CurvePoint, Lane, SlacklineBank, TIME_SLOT_PARAM, VOLUME_SLOT_PARAM, add_point,
    bend_segment, move_point, remove_point, snap,
};
use studio_plugin::{ParamId, ProcessorConfig, Readout, SlotPlay};
use studio_state::AppState;
use studio_ui::{ControlExt as _, ThemeColors, TooltipExt as _};

use super::config::*;
use super::layout_view::{apply, hint, set};
use super::live::LiveParams;
use super::types::ParamEditor;
use super::visual_view::line;

/// What the editor shows and what the pointer is doing on the curve.
#[derive(Debug)]
pub struct SlacklineView {
    pub(super) lane: Lane,
    /// Index into the grid choices.
    grid: usize,
    drag: Option<CurveDrag>,
}

impl Default for SlacklineView {
    fn default() -> Self {
        Self {
            lane: Lane::Time,
            grid: CURVE_GRID_DEFAULT,
            drag: None,
        }
    }
}

/// A curve under drag, saved on release as one undo step.
#[derive(Debug, Clone)]
struct CurveDrag {
    slot: usize,
    grab: Grab,
    points: Vec<CurvePoint>,
}

/// What the pointer holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grab {
    Point(usize),
    /// The segment that ends at `index`, with the tension and the pointer's
    /// height at the press.
    Bend {
        index: usize,
        tension: f32,
        from: f32,
    },
}

/// Maps the plot's pixels to the curve's 0 to 1 axes.
#[derive(Debug, Clone, Copy)]
struct Plot {
    origin: [f32; 2],
    size: [f32; 2],
}

impl Plot {
    fn new(bounds: Bounds<Pixels>, inset: f32) -> Self {
        Self {
            origin: [
                f32::from(bounds.origin.x) + inset,
                f32::from(bounds.origin.y) + inset,
            ],
            size: [
                (f32::from(bounds.size.width) - 2.0 * inset).max(1.0),
                (f32::from(bounds.size.height) - 2.0 * inset).max(1.0),
            ],
        }
    }

    fn screen(self, [x, y]: [f32; 2]) -> Point<Pixels> {
        point(
            px(self.origin[0] + self.size[0] * x),
            px(self.origin[1] + self.size[1] * (1.0 - y)),
        )
    }

    fn value(self, at: Point<Pixels>) -> [f32; 2] {
        [
            (f32::from(at.x) - self.origin[0]) / self.size[0],
            1.0 - (f32::from(at.y) - self.origin[1]) / self.size[1],
        ]
    }

    fn distance(self, at: Point<Pixels>, to: [f32; 2]) -> f32 {
        let to = self.screen(to);
        f32::from(at.x - to.x).hypot(f32::from(at.y - to.y))
    }

    /// Where the bend handle of the segment that ends at `index` sits, if
    /// the segment is wide and steep enough to bend.
    fn bend_handle(self, points: &[CurvePoint], index: usize) -> Option<[f32; 2]> {
        let (from, to) = (points.get(index.checked_sub(1)?)?, points.get(index)?);
        let wide = (to[0] - from[0]) * self.size[0] >= CURVE_BEND_SPAN;
        let steep = (to[1] - from[1]).abs() * self.size[1] >= CURVE_GRAB;
        let middle = (from[0] + to[0]) / 2.0;
        (wide && steep).then(|| [middle, Curve::new(points).value(f64::from(middle)) as f32])
    }

    /// The point or bend handle under `at`, points first.
    fn grab(self, points: &[CurvePoint], at: Point<Pixels>) -> Option<Grab> {
        let nearest = |found: &mut dyn Iterator<Item = (usize, [f32; 2])>| {
            found
                .map(|(index, to)| (index, self.distance(at, to)))
                .filter(|(_, distance)| *distance <= CURVE_GRAB)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(index, _)| index)
        };
        let mut corners = points.iter().map(|[x, y, _]| [*x, *y]).enumerate();
        if let Some(index) = nearest(&mut corners) {
            return Some(Grab::Point(index));
        }
        let mut handles =
            (1..points.len()).filter_map(|index| Some((index, self.bend_handle(points, index)?)));
        nearest(&mut handles).map(|index| Grab::Bend {
            index,
            tension: points[index][2],
            from: f32::from(at.y),
        })
    }
}

/// The curve as a line: its points, with bent segments cut into pieces.
fn outline(points: &[CurvePoint]) -> Vec<[f32; 2]> {
    let curve = Curve::new(points);
    let mut line = Vec::with_capacity(points.len());
    for (index, [x, y, tension]) in points.iter().enumerate() {
        if *tension != 0.0 && index > 0 {
            let from = points[index - 1][0];
            line.extend((1..CURVE_BEND_STEPS).map(|step| {
                let at = from + (x - from) * step as f32 / CURVE_BEND_STEPS as f32;
                [at, curve.value(f64::from(at)) as f32]
            }));
        }
        line.push([*x, *y]);
    }
    line
}

fn fill_area(ring: &[Point<Pixels>], color: Hsla, window: &mut Window) {
    let mut area = PathBuilder::fill();
    area.add_polygon(ring, true);
    if let Ok(area) = area.build() {
        window.paint_path(area, color);
    }
}

fn square(centre: Point<Pixels>, side: f32, color: Hsla, window: &mut Window) {
    let half = px(side / 2.0);
    let corner = point(centre.x - half, centre.y - half);
    let bounds = Bounds::new(corner, size(px(side), px(side)));
    window.paint_quad(fill(bounds, color));
}

/// The filled curve, from its edge at `base` (1 for the time envelope, which
/// hangs from live playback, 0 for volume).
fn paint_curve(
    plot: Plot,
    points: &[CurvePoint],
    base: f32,
    color: Hsla,
    alpha: f32,
    window: &mut Window,
) {
    let shape: Vec<_> = outline(points)
        .into_iter()
        .map(|at| plot.screen(at))
        .collect();
    let (Some(first), Some(last)) = (shape.first(), shape.last()) else {
        return;
    };
    let edge = plot.screen([0.0, base]).y;
    let mut ring = shape.clone();
    ring.extend([point(last.x, edge), point(first.x, edge)]);
    fill_area(&ring, color.opacity(alpha), window);
    line(&shape, color, window);
}

fn paint_editor(
    plot: Plot,
    points: &[CurvePoint],
    lane: Lane,
    divisions: Option<u32>,
    playhead: Option<f32>,
    colors: ThemeColors,
    window: &mut Window,
) {
    let columns = divisions.unwrap_or(CURVE_GUIDES);
    // Time snaps up and down too, so repeats line up with the grid.
    let rows = match lane {
        Lane::Time => columns,
        Lane::Volume => CURVE_GUIDES,
    };
    let guide = |index: u32, count: u32| {
        let color = if (index * CURVE_GUIDES).is_multiple_of(count) {
            colors.grid_bar
        } else {
            colors.grid_beat
        };
        (index as f32 / count as f32, color)
    };
    for (x, color) in (0..=columns).map(|index| guide(index, columns)) {
        line(
            &[plot.screen([x, 0.0]), plot.screen([x, 1.0])],
            color,
            window,
        );
    }
    for (y, color) in (0..=rows).map(|index| guide(index, rows)) {
        line(
            &[plot.screen([0.0, y]), plot.screen([1.0, y])],
            color,
            window,
        );
    }
    paint_curve(
        plot,
        points,
        base(lane),
        colors.accent,
        CURVE_FILL_ALPHA,
        window,
    );
    for index in 1..points.len() {
        if let Some(handle) = plot.bend_handle(points, index) {
            square(plot.screen(handle), CURVE_BEND, colors.text_muted, window);
        }
    }
    for [x, y, _] in points {
        let at = plot.screen([*x, *y]);
        square(at, CURVE_POINT, colors.background, window);
        square(at, CURVE_POINT - 2.0, colors.accent, window);
    }
    if let Some(phase) = playhead {
        let value = Curve::new(points).value(f64::from(phase)) as f32;
        line(
            &[plot.screen([phase, 0.0]), plot.screen([phase, 1.0])],
            colors.playhead,
            window,
        );
        square(
            plot.screen([phase, value]),
            CURVE_PLAYHEAD_DOT,
            colors.playhead,
            window,
        );
    }
}

/// The value the fill hangs from or stands on.
fn base(lane: Lane) -> f32 {
    match lane {
        Lane::Time => 1.0,
        Lane::Volume => 0.0,
    }
}

/// A button of a set where one is on, which stands out from the ghosts.
fn toggle(id: (&'static str, usize), on: bool) -> Button {
    let button = studio_ui::button(id).selected(on);
    if on { button.primary() } else { button.ghost() }
}

fn lane_name(lane: Lane) -> &'static str {
    match lane {
        Lane::Time => CURVE_TIME,
        Lane::Volume => CURVE_VOLUME,
    }
}

fn slot_param(lane: Lane) -> ParamId {
    ParamId(match lane {
        Lane::Time => TIME_SLOT_PARAM,
        Lane::Volume => VOLUME_SLOT_PARAM,
    })
}

/// The bank as saved now; a blob Slackline cannot read shows the factory's.
fn bank(config: &ProcessorConfig) -> SlacklineBank {
    SlacklineBank::from_blob(&config.state.blob).unwrap_or_default()
}

/// Saves `edit` applied to the bank of `key`, as one undo step.
fn change_bank(key: ProcessorKey, cx: &mut App, edit: impl FnOnce(&mut SlacklineBank) -> bool) {
    let project = AppState::global(cx).project.read(cx).project();
    let Some(mut config) = project.processor(key).cloned() else {
        return;
    };
    let mut bank = bank(&config);
    if !edit(&mut bank) {
        return;
    }
    let blob = bank.to_blob();
    if blob != config.state.blob {
        config.state.blob = blob;
        let target = key;
        apply(Edit::SetProcessor { target, config }, cx);
    }
}

impl ParamEditor {
    /// The curve editor and slot bank, or nothing for other processors.
    pub(super) fn slackline_rows(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if config.processor.as_str() != SLACKLINE_ID {
            return None;
        }
        let colors = colors.for_pictures();
        let lane = self.slackline.lane;
        let bank = bank(config);
        let param = slot_param(lane);
        let slot = LiveParams::of(cx, self.key)
            .into_iter()
            .find_map(|(id, value)| (id == param).then_some(value))
            .or_else(|| config.state.param(param))
            .unwrap_or_default();
        let slot = (slot.max(0.0).round() as usize).min(bank.slots(lane).len() - 1);
        let readout = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)
            .and_then(|controller| controller.readout());
        let playing = match readout {
            Some(Readout::Slots(plays)) => Some(match lane {
                Lane::Time => plays.time,
                Lane::Volume => plays.volume,
            }),
            _ => None,
        };
        let about = match lane {
            Lane::Time => CURVE_TIME_HINT,
            Lane::Volume => CURVE_VOLUME_HINT,
        };
        let note = |text: &'static str| div().text_xs().text_color(colors.text_muted).child(text);
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(CONTROL_GAP))
                .child(self.curve_tools(lane, slot, colors, cx))
                .child(self.curve_plot(lane, slot, &bank, playing, colors, cx))
                .child(note(about))
                .child(note(CURVE_HINT))
                .child(self.slot_bank(lane, slot, &bank, playing, colors))
                .into_any_element(),
        )
    }

    /// Which envelope, which grid, and the way back to the factory curve.
    fn curve_tools(
        &self,
        lane: Lane,
        slot: usize,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = self.key;
        let lanes = [Lane::Time, Lane::Volume].map(|choice| {
            toggle((CURVE_LANE_ID, choice as usize), choice == lane)
                .small()
                .label(lane_name(choice))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.slackline.lane = choice;
                    this.slackline.drag = None;
                    cx.notify();
                }))
        });
        let grids = CURVE_GRIDS
            .iter()
            .enumerate()
            .map(|(index, (label, _))| {
                toggle((CURVE_GRID_ID, index), index == self.slackline.grid)
                    .xsmall()
                    .label(*label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.slackline.grid = index;
                        cx.notify();
                    }))
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(CONTROL_GAP))
            .children(lanes)
            .child(div().w(px(GAP)))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(CURVE_SNAP),
            )
            .children(grids)
            .child(div().flex_1())
            .child(
                studio_ui::button(CURVE_RESET_ID)
                    .xsmall()
                    .label(CURVE_RESET)
                    .tip(CURVE_RESET_TOOLTIP)
                    .on_click(move |_, _, cx| {
                        change_bank(key, cx, |bank| bank.restore(lane, slot));
                    }),
            )
            .into_any_element()
    }

    fn curve_plot(
        &self,
        lane: Lane,
        slot: usize,
        bank: &SlacklineBank,
        playing: Option<SlotPlay>,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saved = bank.slots(lane)[slot].clone();
        let shown = match &self.slackline.drag {
            Some(drag) if drag.slot == slot => drag.points.clone(),
            _ => saved.clone(),
        };
        let (_, divisions) = CURVE_GRIDS[self.slackline.grid];
        let playhead = playing
            .filter(|play| play.slot == slot)
            .map(|play| play.phase);
        let editor = cx.entity().downgrade();
        let layer = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let plot = Plot::new(bounds, CURVE_INSET);
                paint_editor(plot, &shown, lane, divisions, playhead, colors, window);
                let (press, motion, release) = (editor.clone(), editor.clone(), editor);
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered_at(event.position, window)
                    {
                        cx.stop_propagation();
                        let _ = press.update(cx, |this, cx| {
                            this.press_curve(plot, slot, &saved, event, cx);
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = motion.update(cx, |this, cx| {
                            this.drag_curve(plot, event.position, cx);
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let _ = release.update(cx, |this, cx| this.drop_curve(cx));
                    }
                });
            },
        )
        .size_full();
        div()
            .id(CURVE_PLOT_ID)
            .debug_selector(|| CURVE_PLOT_ID.to_owned())
            .w_full()
            .h(px(CURVE_HEIGHT))
            .rounded(px(SECTION_CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .cursor_crosshair()
            .child(layer)
            .into_any_element()
    }

    /// `at` on the grid: `x` always, and `y` too on the time envelope.
    fn snapped(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (_, divisions) = CURVE_GRIDS[self.slackline.grid];
        let rows = match self.slackline.lane {
            Lane::Time => divisions,
            Lane::Volume => None,
        };
        [snap(x, divisions), snap(y, rows)]
    }

    /// Alt-click removes the point or straightens the bend under the
    /// pointer. A plain press grabs it, or adds a point and grabs that.
    fn press_curve(
        &mut self,
        plot: Plot,
        slot: usize,
        points: &[CurvePoint],
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let grab = plot.grab(points, event.position);
        if event.modifiers.alt {
            let edited = match grab {
                Some(Grab::Point(index)) => remove_point(points, index),
                Some(Grab::Bend { index, .. }) => bend_segment(points, index, 0.0),
                None => return,
            };
            self.save_curve(slot, edited, cx);
            return;
        }
        let (grab, points) = match grab {
            Some(grab) => (grab, points.to_vec()),
            None => match add_point(points, self.snapped(plot.value(event.position))) {
                Some((points, index)) => (Grab::Point(index), points),
                None => return hint(EDITABLE_FULL.to_owned(), cx),
            },
        };
        self.slackline.drag = Some(CurveDrag { slot, grab, points });
        cx.notify();
    }

    fn drag_curve(&mut self, plot: Plot, at: Point<Pixels>, cx: &mut Context<Self>) {
        let to = self.snapped(plot.value(at));
        let Some(drag) = &mut self.slackline.drag else {
            return;
        };
        drag.points = match drag.grab {
            Grab::Point(index) => move_point(&drag.points, index, to),
            Grab::Bend {
                index,
                tension,
                from,
            } => {
                // The handle follows the pointer: up is a faster rise or a
                // slower fall.
                let up = (from - f32::from(at.y)) / CURVE_BEND_TRAVEL;
                let rising = drag.points[index][1] > drag.points[index - 1][1];
                let bend = if rising { tension - up } else { tension + up };
                bend_segment(&drag.points, index, bend)
            }
        };
        cx.notify();
    }

    fn drop_curve(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.slackline.drag.take() {
            self.save_curve(drag.slot, drag.points, cx);
            cx.notify();
        }
    }

    fn save_curve(&self, slot: usize, points: Vec<CurvePoint>, cx: &mut Context<Self>) {
        let lane = self.slackline.lane;
        change_bank(self.key, cx, |bank| bank.set(lane, slot, points));
    }

    /// Every slot of the envelope as a small picture. The picked one is
    /// filled in, and the one a note or automation plays now has a ring.
    fn slot_bank(
        &self,
        lane: Lane,
        picked: usize,
        bank: &SlacklineBank,
        playing: Option<SlotPlay>,
        colors: ThemeColors,
    ) -> AnyElement {
        let key = self.key;
        let cells = bank.slots(lane).iter().enumerate().map(|(index, points)| {
            let points = points.clone();
            let active = index == picked;
            let ringed = playing.is_some_and(|play| play.slot == index);
            let color = if active {
                colors.accent
            } else {
                colors.text_muted
            };
            let picture = canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let plot = Plot::new(bounds, SLOT_INSET);
                    paint_curve(plot, &points, base(lane), color, CURVE_FILL_ALPHA, window);
                },
            )
            .flex_1()
            .w_full();
            div()
                .id((SLOT_CELL_ID, index))
                .debug_selector(move || format!("{SLOT_CELL_ID}-{index}"))
                .flex()
                .flex_col()
                .h(px(SLOT_CELL_HEIGHT))
                .rounded(px(SECTION_CORNER))
                .border_1()
                .border_color(if ringed {
                    colors.playhead
                } else {
                    colors.border
                })
                .bg(if active {
                    colors.step_off_alt
                } else {
                    colors.background
                })
                .cursor_pointer()
                .control_in(Role::Button, colors)
                .aria_label(slot_label(lane_name(lane), index))
                .aria_selected(active)
                .child(
                    div()
                        .px(px(SLOT_INSET))
                        .text_xs()
                        .line_height(px(SLOT_NUMBER_LINE))
                        .text_color(colors.text_muted)
                        .child((index + 1).to_string()),
                )
                .child(picture)
                .on_click(move |_, _, cx| set(key, slot_param(lane), index as f64, cx))
        });
        div()
            .grid()
            .grid_cols(SLOT_COLUMNS)
            .gap(px(METER_CELL_GAP))
            .children(cells)
            .into_any_element()
    }
}
