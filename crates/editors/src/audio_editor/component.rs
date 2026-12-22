//! Audio editor view: toolbar, waveform and status line.

use std::cell::Cell;
use std::rc::Rc;
use studio_ui::TooltipExt as _;

use gpui::component::button::Button;
use gpui::component::{Disableable as _, Sizable as _};
use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render,
    ScrollEvent, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    px,
};
use studio_media::edit::FrameRange;
use studio_state::AppState;

use super::actions::{Action, Copy, Cut, Delete, Paste, Redo, SelectAll, Undo, file_name};
use super::config::*;
use super::paint::{WavePaint, x_frame};
use super::types::AudioEditor;

impl AudioEditor {
    /// An empty editor that opens what the workspace asks for.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = AppState::global(cx).workspace.clone();
        let subscription = cx.observe(&workspace, |this, workspace, cx| {
            let state = workspace.read(cx);
            if state.audio_editor_request == this.request {
                return;
            }
            this.request = state.audio_editor_request;
            if let Some(path) = state.audio_editor_file.clone() {
                this.load(path, cx);
            }
        });
        Self {
            focus: cx.focus_handle(),
            session: None,
            peaks: None,
            view_start: 0,
            view_frames: MIN_VIEW_FRAMES,
            selection: None,
            cursor: 0,
            anchor: None,
            wave_bounds: Rc::new(Cell::new(Bounds::default())),
            saved: None,
            status: SharedString::default(),
            request: 0,
            _subscriptions: vec![subscription],
        }
    }

    /// The panel title, with the open file's name.
    pub fn panel_title(&self) -> SharedString {
        match self.session.as_ref().and_then(|session| session.source()) {
            Some(path) => {
                let dirty = if self.session.as_ref().is_some_and(|s| s.is_dirty()) {
                    " *"
                } else {
                    ""
                };
                format!("{AUDIO_EDITOR_TITLE} - {}{dirty}", file_name(path)).into()
            }
            None => AUDIO_EDITOR_TITLE.into(),
        }
    }

    fn frame_at(&self, x: gpui::Pixels) -> usize {
        x_frame(
            x,
            self.view_start,
            self.view_frames,
            self.frames(),
            self.wave_bounds.get(),
        )
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let frame = self.frame_at(event.position.x);
        if event.modifiers.shift
            && let Some(range) = self.selection
        {
            let anchor = if frame < range.start {
                range.end
            } else {
                range.start
            };
            self.anchor = Some(anchor);
            self.extend(frame);
        } else {
            self.anchor = Some(frame);
            self.cursor = frame;
            self.selection = None;
        }
        cx.notify();
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) || self.anchor.is_none() {
            return;
        }
        let frame = self.frame_at(event.position.x);
        self.extend(frame);
        cx.notify();
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, cx: &mut Context<Self>) {
        self.anchor = None;
        cx.notify();
    }

    fn extend(&mut self, frame: usize) {
        let Some(anchor) = self.anchor else {
            return;
        };
        let range = FrameRange::new(anchor.min(frame), anchor.max(frame));
        self.selection = (!range.is_empty()).then_some(range);
        self.cursor = range.start;
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE_PIXELS));
        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
        if event.modifiers.secondary(cx) {
            if dy != 0.0 {
                let factor = if dy > 0.0 {
                    ZOOM_FACTOR
                } else {
                    1.0 / ZOOM_FACTOR
                };
                self.zoom(factor, cx);
            }
            return;
        }
        let pixels = if dx.abs() > dy.abs() { -dx } else { -dy };
        if pixels != 0.0 {
            self.scroll(pixels / SCROLL_PIXELS_PER_VIEW, cx);
        }
    }

    fn tool(
        &self,
        spec: ToolSpec,
        enabled: bool,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Button {
        let (id, label, tooltip) = spec;
        use std::rc::Rc;
        let action: Option<Rc<dyn gpui::Action>> = match spec {
            UNDO => Some(Rc::new(Undo)),
            REDO => Some(Rc::new(Redo)),
            CUT => Some(Rc::new(Cut)),
            COPY => Some(Rc::new(Copy)),
            PASTE => Some(Rc::new(Paste)),
            DELETE => Some(Rc::new(Delete)),
            _ => None,
        };
        studio_ui::button(id)
            .xsmall()
            .label(label)
            .action_tip(tooltip, action)
            .disabled(!enabled)
            .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.session.is_some();
        let selected = self.selection.is_some();
        let (can_undo, can_redo, can_paste) =
            self.session.as_ref().map_or((false, false, false), |s| {
                (s.can_undo(), s.can_redo(), s.has_clipboard())
            });
        let act =
            |action: Action| move |this: &mut Self, cx: &mut Context<Self>| this.act(action, cx);
        div()
            .id(TOOLBAR_ID)
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .child(self.tool(UNDO, can_undo, |this, cx| this.undo(cx), cx))
            .child(self.tool(REDO, can_redo, |this, cx| this.redo(cx), cx))
            .child(self.tool(CUT, selected, act(Action::Cut), cx))
            .child(self.tool(COPY, selected, act(Action::Copy), cx))
            .child(self.tool(PASTE, can_paste, act(Action::Paste), cx))
            .child(self.tool(DELETE, selected, act(Action::Delete), cx))
            .child(self.tool(TRIM, selected, act(Action::Trim), cx))
            .child(self.tool(SILENCE, open, act(Action::Silence), cx))
            .child(self.tool(NORMALIZE, open, act(Action::Normalize), cx))
            .child(self.tool(REVERSE, open, act(Action::Reverse), cx))
            .child(self.tool(FADE_IN, open, act(Action::FadeIn), cx))
            .child(self.tool(FADE_OUT, open, act(Action::FadeOut), cx))
            .child(self.tool(GAIN_UP, open, act(Action::Gain(GAIN_STEP_DB)), cx))
            .child(self.tool(GAIN_DOWN, open, act(Action::Gain(-GAIN_STEP_DB)), cx))
            .child(self.tool(INSERT_SILENCE, open, act(Action::InsertSilence), cx))
            .child(self.tool(ZOOM_IN, open, |this, cx| this.zoom(ZOOM_FACTOR, cx), cx))
            .child(self.tool(
                ZOOM_OUT,
                open,
                |this, cx| this.zoom(1.0 / ZOOM_FACTOR, cx),
                cx,
            ))
            .child(self.tool(ZOOM_FIT, open, |this, cx| this.zoom_fit(cx), cx))
            .child(self.tool(SAVE_AS, open, |this, cx| this.save_as(cx), cx))
            .child(self.tool(SEND, open, |this, cx| this.send_to_playlist(cx), cx))
    }

    /// Length, rate, channels and the selection, as text.
    fn info(&self) -> SharedString {
        let Some(session) = self.session.as_ref() else {
            return SharedString::default();
        };
        let doc = session.doc();
        let rate = f64::from(doc.sample_rate.max(1));
        let seconds = |frames: usize| frames as f64 / rate;
        let mut text = format!(
            "{:.3} s  {} Hz  {} ch  cursor {:.3} s",
            seconds(doc.frames()),
            doc.sample_rate,
            doc.channels(),
            seconds(self.cursor),
        );
        if let Some(range) = self.selection {
            text.push_str(&format!(
                "  selection {:.3}-{:.3} s ({:.3} s)",
                seconds(range.start),
                seconds(range.end),
                seconds(range.len()),
            ));
        }
        text.into()
    }
}

impl Focusable for AudioEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AudioEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = studio_ui::theme(cx).colors;
        let root = div()
            .id("audio-editor")
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(AUDIO_EDITOR_TITLE)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.redo(cx)))
            .on_action(cx.listener(|this, _: &Cut, _, cx| this.act(Action::Cut, cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.act(Action::Copy, cx)))
            .on_action(cx.listener(|this, _: &Paste, _, cx| this.act(Action::Paste, cx)))
            .on_action(cx.listener(|this, _: &Delete, _, cx| this.act(Action::Delete, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .p(px(PADDING))
            .bg(colors.panel)
            .text_color(colors.text);
        if self.session.is_none() {
            let text = if self.status.is_empty() {
                SharedString::from(EMPTY)
            } else {
                self.status.clone()
            };
            return root
                .child(div().text_sm().text_color(colors.text_muted).child(text))
                .into_any_element();
        }
        let painter = WavePaint {
            peaks: self.peaks.clone(),
            view_start: self.view_start,
            view_frames: self.view_frames,
            selection: self.selection,
            cursor: self.cursor,
            background: colors.background,
            wave: colors.clip_audio,
            selected: colors.selection,
            cursor_color: colors.accent,
            center: colors.grid_beat,
        };
        let bounds_out = self.wave_bounds.clone();
        let wave = div()
            .id(WAVE_ID)
            .w_full()
            .h(px(WAVE_HEIGHT))
            .flex_grow(1.0)
            .border_1()
            .border_color(colors.border)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, window, cx| this.mouse_down(event, window, cx)),
            )
            .on_mouse_move(cx.listener(|this, event, _, cx| this.mouse_move(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.mouse_up(event, cx)),
            )
            .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx)))
            .child(
                canvas(
                    move |bounds, _, _| bounds_out.set(bounds),
                    move |bounds, (), window, _| painter.paint(bounds, window),
                )
                .size_full(),
            );
        root.child(self.toolbar(cx))
            .child(wave)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(self.info())
                    .child(self.status.clone()),
            )
            .into_any_element()
    }
}
