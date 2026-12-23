//! Tool strip, timeline event wiring and drag targets.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, DispatchPhase, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Styled as _, Window, canvas,
    div, px, relative,
};
use studio_core::{SampleId, SnapRound, WaveformPeaks};
use studio_state::{AppState, DraggedPattern, DraggedSample};
use studio_ui::{FlIcon, ToolButton, ToolStyle, theme};

use super::Editor;
use crate::piano_roll::config::{COLOR_SWATCH_LEFT, COLOR_SWATCH_TOP};
use crate::piano_roll::side_controls::{color_swatch, lane_target};
use crate::playlist::config::INSERT_TRACK;
use crate::playlist::interaction::{drop_audio, drop_pattern};
use crate::shared::header::header_items;
use crate::shared::{config::*, types::Kind};

impl Editor {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let state = self.header_state(cx.entity().downgrade());
        div()
            .h(px(TOOLBAR_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(px(TOOL_GAP))
            .gap(px(TOOL_GAP))
            .text_size(px(HEADER_TEXT_SIZE))
            .bg(colors.title_bar)
            .border_b_1()
            .border_color(colors.border)
            .children(header_items(&state, cx))
    }

    /// Buttons over the canvas in the space left of the grid.
    fn side_controls(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sizes = theme(cx).sizes;
        let editor = cx.entity().downgrade();
        if self.kind == Kind::Playlist {
            let top = (sizes.ruler_height - sizes.title_tool) / 2.0;
            let insert = ToolButton::new(INSERT_TRACK_BUTTON_ID, FlIcon::Add, false)
                .style(ToolStyle::Flat)
                .tip(INSERT_TRACK.into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.insert_track(this.selected_row, cx);
                }));
            let place = div().absolute().left(px(INSERT_TRACK_INSET)).top(top);
            return vec![place.child(insert).into_any_element()];
        }
        let swatch = div()
            .absolute()
            .left(px(COLOR_SWATCH_LEFT))
            .top(px(COLOR_SWATCH_TOP))
            .child(color_swatch(self.piano, editor.clone(), cx));
        let mut controls = vec![swatch.into_any_element()];
        if self.velocity {
            // Sized as `Layout` sizes the event lane, so the button stays at
            // its top while the panel resizes.
            let lane = div()
                .h(px(self.lane_height))
                .max_h(relative(VELOCITY_LANE_SHARE))
                .overflow_hidden()
                .child(lane_target(self.piano, editor));
            let column = div()
                .absolute()
                .left(px(PIANO_MARGIN_LEFT))
                .top(sizes.ruler_height)
                .bottom(px(PIANO_MARGIN_BOTTOM))
                .w(sizes.piano_key_width)
                .flex()
                .flex_col()
                .justify_end()
                .child(lane);
            controls.push(column.into_any_element());
        }
        controls
    }

    pub(super) fn render_timeline(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut view = div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .when(self.resize_hover, |this| this.cursor_ew_resize())
            .when(self.divider_hover, |this| this.cursor_ns_resize())
            .child(self.layers())
            .children(self.side_controls(cx))
            .on_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if matches!(
                    event.button,
                    MouseButton::Left | MouseButton::Middle | MouseButton::Right
                ) {
                    this.press(event, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_scroll(cx.listener(|this, event, _, cx| {
                this.scroll(event, cx);
                cx.stop_propagation();
            }));
        if self.kind == Kind::Playlist {
            view = view.on_drop(cx.listener(|this, pattern: &DraggedPattern, window, cx| {
                this.focus.focus(window, cx);
                let position = window.mouse_position();
                if this.layout.get().grid().contains(&position)
                    && let Some(track) = this.row_at(position).and_then(|row| this.model.track(row))
                {
                    let start = this.snapped(position, false, SnapRound::Floor);
                    drop_pattern(pattern.pattern, track, start, DROP_PATTERN, cx);
                }
            })).on_drop(cx.listener(|this, sample: &DraggedSample, window, cx| {
                this.focus.focus(window, cx);
                let position = window.mouse_position();
                if this.layout.get().grid().contains(&position)
                    && let Some(track) = this.row_at(position).and_then(|row| this.model.track(row))
                {
                    let start = this.snapped(position, false, SnapRound::Floor);
                    let sample = sample.clone();
                    let generation = this.generation;
                    let store = AppState::global(cx).samples.clone();
                    let task = store.update(cx, |store, cx| store.load(sample.path.clone(), cx));
                    cx.spawn(async move |editor, cx| {
                        let result = task.await;
                        let _ = editor.update(cx, |editor, cx| {
                            if editor.generation != generation {
                                return;
                            }
                            match result {
                                Ok(id) => drop_audio(id, &sample, track, start, DROP_AUDIO, cx),
                                Err(error) => {
                                    tracing::warn!(%error, path = %sample.path.display(), "audio drop failed");
                                    let workspace = AppState::global(cx).workspace.clone();
                                    workspace.update(cx, |workspace, cx| workspace.set_hint(error.to_string(), cx));
                                }
                            }
                        });
                    }).detach();
                }
            }));
        }
        {
            let owner = cx.entity().downgrade();
            let motion = owner.clone();
            view = view.child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                let _ = motion.update(cx, |editor, cx| editor.motion(event, cx));
                            }
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture {
                                let _ = owner.update(cx, |editor, cx| editor.release(event, cx));
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            );
        }
        if let Some(properties) = &self.properties {
            view = view.child(properties.render(self.layout.get(), cx));
        }
        view
    }

    pub(crate) fn set_waveform_peaks(
        &mut self,
        id: SampleId,
        peaks: Arc<WaveformPeaks>,
        cx: &mut Context<Self>,
    ) {
        self.preview_peaks.insert(id, peaks);
        self.redraw(cx);
    }
}
