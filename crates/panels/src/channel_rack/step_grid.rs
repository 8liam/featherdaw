//! Step grid and miniature piano roll.

use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::{
    BorderStyle, Bounds, Context, DispatchPhase, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, Styled as _, WeakEntity, Window, canvas,
    fill, outline, point, px, size,
};
pub(super) use studio_core::rack::pattern_steps;
use studio_core::time::{step_to_tick, ticks_per_step};
use studio_core::{ChannelId, Note, Tick};
use studio_state::AppState;
use studio_state::steps::{plain_lane, step_cell};
use studio_ui::{ThemeColors, theme};

use super::config::*;
use super::types::ChannelRack;

pub(super) type StepPreview = Option<(RangeInclusive<u32>, bool)>;

pub(super) struct StepGrid {
    rack: WeakEntity<ChannelRack>,
    channel: ChannelId,
    revision: Option<u64>,
    steps: u32,
    /// Steps the channel plays: its loop length, else `steps`.
    active: u32,
    preview: StepPreview,
    cursor: Option<u32>,
    content: GridContent,
}

enum GridContent {
    Steps(Rc<[u32]>),
    Melody(Rc<[Note]>),
}

impl StepGrid {
    pub(super) fn new(rack: WeakEntity<ChannelRack>, channel: ChannelId) -> Self {
        Self {
            rack,
            channel,
            revision: None,
            steps: 0,
            active: 0,
            preview: None,
            cursor: None,
            content: GridContent::Steps(Rc::from([])),
        }
    }

    pub(super) fn needs_update(
        &self,
        revision: u64,
        (steps, active): (u32, u32),
        preview: &StepPreview,
        cursor: Option<u32>,
    ) -> bool {
        self.revision != Some(revision)
            || self.steps != steps
            || self.active != active
            || &self.preview != preview
            || self.cursor != cursor
    }

    pub(super) fn sync(
        &mut self,
        revision: u64,
        (steps, active): (u32, u32),
        notes: &[Note],
        preview: StepPreview,
        cursor: Option<u32>,
    ) {
        if self.revision != Some(revision) {
            self.content = if plain_lane(notes) {
                GridContent::Steps(notes.iter().filter_map(step_cell).collect())
            } else {
                GridContent::Melody(Rc::from(notes))
            };
            self.revision = Some(revision);
        }
        self.steps = steps;
        self.active = active;
        self.preview = preview;
        self.cursor = cursor;
    }

    pub(super) fn width(steps: u32, pad_width: Pixels) -> Pixels {
        (pad_width + px(STEP_GAP)) * steps as f32
    }
}

impl Render for StepGrid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let step_width = palette.sizes.step_width + px(STEP_GAP);
        let rack = self.rack.clone();
        let channel = self.channel;
        let count = self.steps;
        let active = self.active;
        let preview = self.preview.clone();
        let cursor = self.cursor.filter(|step| *step < count);
        let pads = match &self.content {
            GridContent::Steps(pads) => Some(pads.clone()),
            GridContent::Melody(_) => None,
        };
        let melody = match &self.content {
            GridContent::Steps(_) => None,
            GridContent::Melody(notes) => Some(notes.clone()),
        };
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if let Some(notes) = &melody {
                    paint_melody(notes, bounds, count, palette.colors, window);
                    // FL: click shows or hides the piano roll, right-click opens it
                    // centered on the clicked notes.
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble
                            && hitbox.is_hovered_at(event.position, window)
                        {
                            let workspace = AppState::global(cx).workspace.clone();
                            match event.button {
                                MouseButton::Left => workspace
                                    .update(cx, |state, cx| state.toggle_piano_roll(channel, cx)),
                                MouseButton::Right => {
                                    let at = melody_tick(bounds, count, event.position);
                                    workspace.update(cx, |state, cx| {
                                        state.open_piano_roll_at(None, channel, at, None, cx)
                                    })
                                }
                                _ => return,
                            }
                            cx.stop_propagation();
                        }
                    });
                    return;
                }
                let Some(pads) = pads.as_ref() else { return };
                paint_steps(
                    bounds,
                    (count, active),
                    step_width,
                    pads,
                    &preview,
                    palette.colors,
                    window,
                );
                if let Some(step) = cursor {
                    paint_cursor(bounds, step, step_width, palette.colors, window);
                }

                let down = rack.clone();
                let lit = pads.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && hitbox.is_hovered_at(event.position, window)
                        && matches!(event.button, MouseButton::Left | MouseButton::Right)
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        // Shift+right-click opens the piano roll at the step.
                        if event.button == MouseButton::Right && event.modifiers.shift {
                            let at = step_to_tick(u64::from(step));
                            let workspace = AppState::global(cx).workspace.clone();
                            workspace.update(cx, |state, cx| {
                                state.open_piano_roll_at(None, channel, at, None, cx)
                            });
                            cx.stop_propagation();
                            return;
                        }
                        let paint =
                            event.button == MouseButton::Left && lit.binary_search(&step).is_err();
                        let _ = down.update(cx, |rack, cx| {
                            rack.start_step(channel, step, paint, event.button, window, cx);
                        });
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && let Some(button) = event.pressed_button
                        && let Some(step) = step_at(event.position, bounds, count, step_width)
                    {
                        let _ =
                            rack.update(cx, |rack, cx| rack.extend_step(channel, step, button, cx));
                    }
                });
            },
        )
        .size_full()
    }
}

fn step_at(
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    count: u32,
    width: Pixels,
) -> Option<u32> {
    if !bounds.contains(&position) {
        return None;
    }
    let step = (f32::from(position.x - bounds.origin.x) / f32::from(width)) as u32;
    (step < count).then_some(step)
}

fn paint_steps(
    bounds: Bounds<Pixels>,
    (count, active): (u32, u32),
    width: Pixels,
    pads: &[u32],
    preview: &StepPreview,
    colors: ThemeColors,
    window: &mut Window,
) {
    let clipped = bounds.intersect(&window.content_mask().bounds);
    let cell_width = f32::from(width);
    let start = (f32::from(clipped.origin.x - bounds.origin.x) / cell_width).floor() as u32;
    let end = (f32::from(clipped.right() - bounds.origin.x) / cell_width).ceil() as u32;
    for step in start..end.min(count) {
        let on = preview
            .as_ref()
            .filter(|(range, _)| range.contains(&step))
            .map_or_else(|| pads.binary_search(&step).is_ok(), |(_, paint)| *paint);
        let color = studio_ui::step_color(colors, on, false, step);
        // Steps past the channel's loop do not play.
        let color = if step < active {
            color
        } else {
            color.opacity(STEP_OUTSIDE_LOOP_OPACITY)
        };
        let origin = point(bounds.origin.x + width * step as f32, bounds.origin.y);
        let outer = size(width - px(STEP_GAP), bounds.size.height);
        let inset = px(STEP_BORDER);
        window.paint_quad(
            fill(
                Bounds::new(
                    origin + point(inset, inset),
                    size(outer.width - inset * 2.0, outer.height - inset * 2.0),
                ),
                color,
            )
            .corner_radii(px(studio_ui::STEP_CORNER)),
        );
    }
}

/// The line around the step the keyboard edits.
fn paint_cursor(
    bounds: Bounds<Pixels>,
    step: u32,
    width: Pixels,
    colors: ThemeColors,
    window: &mut Window,
) {
    window.paint_quad(
        outline(
            Bounds::new(
                point(bounds.origin.x + width * step as f32, bounds.origin.y),
                size(width - px(STEP_GAP), bounds.size.height),
            ),
            colors.focus,
            BorderStyle::Solid,
        )
        .border_widths(px(STEP_CURSOR_WIDTH))
        .corner_radii(px(studio_ui::STEP_CORNER)),
    );
}

/// The pattern tick under `position` in a mini piano roll of `count` steps.
fn melody_tick(bounds: Bounds<Pixels>, count: u32, position: Point<Pixels>) -> Tick {
    let duration = u64::from(count) * ticks_per_step().0;
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return Tick::ZERO;
    }
    let share = (f32::from(position.x - bounds.origin.x) / width).clamp(0.0, 1.0);
    Tick(((duration as f32 * share) as u64).min(duration.saturating_sub(1)))
}

fn paint_melody(
    notes: &[Note],
    bounds: Bounds<Pixels>,
    count: u32,
    colors: ThemeColors,
    window: &mut Window,
) {
    window.paint_quad(fill(bounds, colors.panel_header));
    let duration = u64::from(count) * ticks_per_step().0;
    let scale = f32::from(bounds.size.width) / duration as f32;
    let clipped = bounds.intersect(&window.content_mask().bounds);
    let left = (f32::from(clipped.origin.x - bounds.origin.x) / scale) as u64;
    let right = (f32::from(clipped.right() - bounds.origin.x) / scale).ceil() as u64;
    let longest = notes.iter().map(|note| note.length.0).max().unwrap_or(0);
    let first = notes.partition_point(|note| note.start.0 < left.saturating_sub(longest));
    let low = notes.iter().map(|note| note.key).min().unwrap_or(0);
    let high = notes.iter().map(|note| note.key).max().unwrap_or(low);
    let range = f32::from(high.saturating_sub(low)).max(1.0);
    let note_height = px(MINI_NOTE_HEIGHT);
    for note in notes[first..]
        .iter()
        .take_while(|note| note.start.0 < right.min(duration))
    {
        let end = note.start.0.saturating_add(note.length.0).min(duration);
        if end <= left {
            continue;
        }
        let x = bounds.origin.x + px(note.start.0 as f32 * scale);
        let y = bounds.origin.y
            + (bounds.size.height - note_height) * (f32::from(high - note.key) / range);
        let width = px(((end - note.start.0) as f32 * scale).max(MINI_NOTE_HEIGHT));
        window.paint_quad(fill(
            Bounds::new(point(x, y), size(width, note_height)),
            if note.muted {
                colors.muted
            } else {
                colors.note
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};
    use studio_core::Tick;
    use studio_core::time::ticks_per_step;

    #[test]
    fn melody_tick_maps_the_click_across_the_pattern() {
        let bounds = Bounds::new(point(px(100.0), px(0.0)), size(px(160.0), px(20.0)));
        let step = ticks_per_step().0;
        let at = |x: f32| super::melody_tick(bounds, 16, point(px(x), px(5.0)));
        assert_eq!(at(100.0), Tick::ZERO);
        assert_eq!(at(180.0), Tick(step * 8));
        assert_eq!(at(400.0), Tick(step * 16 - 1));
        assert_eq!(at(0.0), Tick::ZERO);
    }
}
