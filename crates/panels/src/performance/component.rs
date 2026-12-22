//! Launch grid view.

use std::ops::Range;

use gpui::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use studio_core::audio::LaunchTarget;
use studio_core::{
    ClipSource, LaunchContent, LaunchSlot, MAX_LAUNCH_SCENES, PlaylistTrackId, Project, Tick,
};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent};
use studio_ui::{Theme, theme};

use super::config::*;
use super::edits::{fill, hint, slot_at, whole};
use super::types::{Cell, CellSlot, Column, Performance};

impl Performance {
    /// Creates the view.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, engine) = (app.project.clone(), app.engine.clone());
        let subscriptions = vec![
            cx.subscribe(&project, |this, _, event, cx| match event {
                ProjectEvent::Loaded => {
                    this.held = None;
                    cx.notify();
                }
                // Slots show names and colors of patterns and channels.
                ProjectEvent::Changed(
                    ChangeScope::Playlist
                    | ChangeScope::Patterns
                    | ChangeScope::Channels
                    | ChangeScope::All,
                ) => cx.notify(),
                _ => {}
            }),
            cx.observe(&engine, |_, _, cx| cx.notify()),
            cx.subscribe(&engine, |_, engine, event, cx| {
                let playing = || {
                    let mut lanes = engine.read(cx).state().launch.lanes.iter().flatten();
                    lanes.any(|lane| lane.playing.is_some())
                };
                if matches!(event, EngineEvent::PlayheadMoved) && playing() {
                    cx.notify();
                }
            }),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            held: None,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Mouse down on a slot or scene.
    pub(super) fn press(&mut self, target: LaunchTarget, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let engine = app.engine.clone();
        if !app.project.read(cx).project().performance.enabled {
            hint(OFF_HINT, cx);
        } else if engine.update(cx, |bridge, cx| bridge.launch(target, None, cx)) {
            self.held = Some(target);
        } else {
            hint(NO_ENGINE_HINT, cx);
        }
    }

    /// Mouse down on a cell: launches it, or puts the selected pattern in an
    /// empty one.
    pub(super) fn press_cell(&mut self, track: PlaylistTrackId, scene: u8, cx: &mut Context<Self>) {
        if slot_at(track, scene, cx).is_some() {
            return self.press(LaunchTarget::Slot { track, scene }, cx);
        }
        let pattern = AppState::global(cx).workspace.read(cx).current_pattern;
        let source = ClipSource::Pattern {
            pattern,
            offset: Tick::ZERO,
        };
        fill(track, scene, whole(source), cx);
    }

    /// Mouse up anywhere, which ends gate slots.
    fn release(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.held.take() {
            let engine = AppState::global(cx).engine.clone();
            engine.update(cx, |bridge, _| bridge.release_launch(target));
        }
    }

    /// Stops one track, or all of them, on the launch grid.
    pub(super) fn stop(&mut self, track: Option<PlaylistTrackId>, cx: &mut Context<Self>) {
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |bridge, _| bridge.stop_launches(track, None));
    }

    /// The columns in view, so a project with hundreds of tracks draws only
    /// those.
    fn visible_columns(&self, count: usize) -> Range<usize> {
        let width = f32::from(self.scroll.bounds().size.width);
        if width <= 0.0 {
            return 0..count.min(FIRST_COLUMNS);
        }
        let step = COLUMN_WIDTH + GAP;
        let left = -f32::from(self.scroll.offset().x);
        let first = ((left / step).floor().max(0.0) as usize).min(count);
        let last = ((left + width) / step).ceil().max(0.0) as usize;
        first..last.clamp(first, count)
    }

    fn columns(&self, range: Range<usize>, cx: &App) -> Vec<Column> {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let engine = app.engine.read(cx).state();
        project.playlist.tracks[range]
            .iter()
            .map(|track| {
                let lane = engine.launch.lane(track.id);
                let playing = lane.and_then(|lane| lane.playing);
                let queued = lane.and_then(|lane| lane.queued);
                let cells = (0..MAX_LAUNCH_SCENES).map(|scene| Cell {
                    slot: project
                        .performance
                        .slot(track.id, scene)
                        .map(|slot| cell_slot(project, slot)),
                    progress: playing
                        .filter(|playing| playing.scene == scene)
                        .map(|playing| playing.progress(engine.playhead)),
                    queued: queued.is_some_and(|queued| queued.scene == Some(scene)),
                });
                Column {
                    track: track.id,
                    name: track.name.clone().into(),
                    color: Theme::project_color(track.color),
                    cells: cells.collect(),
                    playing: playing.is_some(),
                    stopping: queued.is_some_and(|queued| queued.scene.is_none()),
                }
            })
            .collect()
    }
}

/// Name, color and settings of a filled slot.
fn cell_slot(project: &Project, slot: &LaunchSlot) -> CellSlot {
    let clip = match slot.content {
        LaunchContent::Clip { source, .. } => match source {
            ClipSource::Pattern { pattern, .. } => project
                .pattern(pattern)
                .map(|pattern| (pattern.name.as_str(), pattern.color)),
            ClipSource::Audio { channel, .. } => project
                .channel(channel)
                .map(|channel| (channel.name.as_str(), channel.color)),
            ClipSource::Automation { .. } => None,
        },
        LaunchContent::Stop => None,
    };
    let name = match (clip, slot.content) {
        (Some((name, _)), _) => name,
        (None, LaunchContent::Stop) => STOP_SLOT,
        (None, LaunchContent::Clip { .. }) => MISSING,
    };
    CellSlot {
        name: name.to_owned().into(),
        color: clip.map(|(_, color)| Theme::project_color(color)),
        mode: slot.mode,
        key: slot.key,
    }
}

impl Focusable for Performance {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Performance {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let project = AppState::global(cx).project.read(cx).project();
        let enabled = project.performance.enabled;
        let count = project.playlist.tracks.len();
        let range = self.visible_columns(count);
        let step = COLUMN_WIDTH + GAP;
        let before = range.start as f32 * step;
        let after = (count - range.end) as f32 * step;
        let columns = self.columns(range, cx);
        let columns: Vec<_> = columns
            .into_iter()
            .map(|column| self.render_column(column, enabled, cx).into_any_element())
            .collect();
        div()
            .id("performance")
            .debug_selector(|| "performance".into())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .bg(colors.panel)
            .text_color(colors.text)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.release(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.release(cx)),
            )
            .child(
                div()
                    .flex()
                    .p(px(PADDING))
                    .gap(px(GAP))
                    .child(self.render_scenes(enabled, cx))
                    .child(
                        div()
                            .id("performance-tracks")
                            .flex_1()
                            .min_w_0()
                            .overflow_x_scroll()
                            .track_scroll(&self.scroll)
                            .child(
                                div()
                                    .flex()
                                    .w(px(count as f32 * step))
                                    .child(div().flex_none().w(px(before)))
                                    .children(columns)
                                    .child(div().flex_none().w(px(after))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
