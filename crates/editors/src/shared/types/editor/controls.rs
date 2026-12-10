//! Tool strip, timeline event wiring and drag targets.

use std::sync::Arc;

use gpui::assets::IconName;
use gpui::component::{Selectable as _, Sizable as _, button::Button};
use gpui::{
    Context, DispatchPhase, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Styled as _, Window, canvas, div, px,
};
use studio_core::{SampleId, SnapRound, WaveformPeaks};
use studio_state::{AppState, DraggedPattern, DraggedSample, EditTool};
use studio_ui::{ToolButton, theme};

use super::Editor;
use crate::piano_roll::menus::{chord_menu, ghost_toggle, notes_menu, scale_menu};
use crate::playlist::config::{RULER_BUTTON_ID, RULER_TIME_LABEL, RULER_TOOLTIP};
use crate::playlist::interaction::{drop_audio, drop_pattern};
use crate::playlist::ruler::RulerMode;
use crate::shared::actions::Command;
use crate::shared::{config::*, types::Kind};

impl Editor {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let tools = [
            (EditTool::Draw, IconName::Pencil, DRAW),
            (EditTool::Paint, IconName::Paintbrush, PAINT),
            (EditTool::Delete, IconName::Eraser, DELETE),
            (EditTool::Select, IconName::SquareDashedMousePointer, SELECT),
            (EditTool::Slice, IconName::Scissors, SLICE),
            (EditTool::Mute, IconName::VolumeX, MUTE),
            (EditTool::Zoom, IconName::ZoomIn, ZOOM),
        ];
        let mut bar = div()
            .h(px(TOOLBAR_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(px(TOOL_GAP))
            .gap(px(TOOL_GAP))
            .bg(colors.panel)
            .border_b_1()
            .border_color(colors.border);
        for (tool, icon, label) in tools {
            let focus = self.focus.clone();
            bar = bar.child(
                ToolButton::new(label, icon, self.settings.tool == tool)
                    .tooltip(label.into())
                    .on_click(move |_, window, cx| {
                        focus.focus(window, cx);
                        Self::set_tool(tool, cx);
                    }),
            );
        }
        if self.kind == Kind::PianoRoll {
            let editor = cx.entity().downgrade();
            bar = bar
                .child(div().w(px(TOOL_GAP)))
                .child(scale_menu(self.piano, editor.clone()))
                .child(chord_menu(self.piano, editor.clone()))
                .child(notes_menu(self.piano, editor.clone()))
                .child(ghost_toggle(self.piano, editor));
        }
        if self.kind == Kind::Playlist {
            let editor = cx.entity().downgrade();
            bar = bar.child(div().w(px(TOOL_GAP))).child(
                Button::new(RULER_BUTTON_ID)
                    .small()
                    .label(RULER_TIME_LABEL)
                    .tooltip(RULER_TOOLTIP)
                    .selected(self.ruler == RulerMode::Time)
                    .on_click(move |_, window, cx| {
                        let _ = editor.update(cx, |editor, cx| {
                            editor.command(Command::RulerMode, window, cx)
                        });
                    }),
            );
        }
        bar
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
            .child(self.layers())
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
