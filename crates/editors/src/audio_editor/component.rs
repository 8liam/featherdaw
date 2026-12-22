//! Audio editor view: toolbar, waveform and status line.

use std::cell::Cell;
use std::rc::Rc;
use studio_ui::TooltipExt as _;

use gpui::component::button::Button;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::{Disableable as _, Selectable as _, Sizable as _};
use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render,
    ScrollEvent, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    px,
};
use studio_core::FadeCurve;
use studio_media::edit::{DEFAULT_NOISE_AMOUNT, FrameRange};
use studio_state::AppState;
use studio_ui::{Knob, KnobSize};

use super::actions::{Action, Copy, Cut, Delete, Paste, Redo, SelectAll, Undo, file_name};
use super::config::*;
use super::paint::{FineView, WavePaint, x_frame};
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
                let target = state.audio_editor_target;
                this.load(path, target, cx);
            }
        });
        Self {
            focus: cx.focus_handle(),
            session: None,
            file: None,
            peaks: None,
            requested: 0,
            opened: 0,
            target: None,
            view_start: 0,
            view_frames: MIN_VIEW_FRAMES,
            selection: None,
            cursor: 0,
            anchor: None,
            snap: false,
            curve: FadeCurve::default(),
            noise_amount: DEFAULT_NOISE_AMOUNT,
            recording: false,
            wave_bounds: Rc::new(Cell::new(Bounds::default())),
            saved: None,
            status: SharedString::default(),
            request: 0,
            _subscriptions: vec![subscription],
        }
    }

    /// The panel title, with the open file's name.
    pub fn panel_title(&self) -> SharedString {
        let file = self.file.as_ref();
        match file.and_then(|file| Some((file.source.as_deref()?, file.dirty))) {
            Some((path, dirty)) => {
                let mark = if dirty { " *" } else { "" };
                format!("{AUDIO_EDITOR_TITLE} - {}{mark}", file_name(path)).into()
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
        if self.anchor.take().is_some() {
            self.snap_selection();
        }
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

    /// A toolbar button that opens a menu of `choices`, each an action.
    fn menu<T: std::marker::Copy + 'static, const N: usize>(
        &self,
        spec: ToolSpec,
        enabled: bool,
        choices: [(&'static str, T); N],
        checked: Option<fn(&Self, T) -> bool>,
        pick: impl Fn(&mut Self, T, &mut Context<Self>) + std::marker::Copy + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, label, tooltip) = spec;
        let editor = cx.weak_entity();
        studio_ui::button(id)
            .xsmall()
            .label(label)
            .tip(tooltip)
            .disabled(!enabled)
            .dropdown_menu(move |menu, _, cx| {
                choices.into_iter().fold(menu, |menu, (label, choice)| {
                    let picked = editor.clone();
                    let on = checked.is_some_and(|checked| {
                        editor
                            .read_with(cx, |this, _| checked(this, choice))
                            .unwrap_or(false)
                    });
                    menu.item(PopupMenuItem::new(label).checked(on).on_click(
                        move |_, window, cx| {
                            let _ = picked.update(cx, |this, cx| {
                                window.focus(&this.focus, cx);
                                pick(this, choice, cx);
                            });
                        },
                    ))
                })
            })
            .into_any_element()
    }

    /// How much Reduce noise takes away.
    fn noise_knob(&self, cx: &mut Context<Self>) -> Knob {
        let editor = cx.weak_entity();
        Knob::new(NOISE_KNOB_ID, self.noise_amount)
            .size(KnobSize::Compact)
            .label(NOISE_KNOB.into())
            .value_text(|value| format!("{:.0}%", value * PERCENT).into())
            .default_value(DEFAULT_NOISE_AMOUNT)
            .on_change(move |value, _, cx| {
                let _ = editor.update(cx, |this, cx| {
                    this.noise_amount = value.clamp(0.0, 1.0);
                    cx.notify();
                });
            })
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Nothing can be edited while a background edit holds the session.
        let ready = self.session.is_some();
        let open = self.file.is_some();
        let selected = ready && self.selection.is_some();
        let session = self.session.as_ref();
        let can_undo = session.is_some_and(|s| s.can_undo());
        let can_redo = session.is_some_and(|s| s.can_redo());
        let can_paste = session.is_some_and(|s| s.has_clipboard());
        let has_noise = session.is_some_and(|s| s.has_noise_profile());
        let act =
            |action: Action| move |this: &mut Self, cx: &mut Context<Self>| this.act(action, cx);
        let record = if self.recording { STOP } else { RECORD };
        div()
            .id(TOOLBAR_ID)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(GAP))
            .child(self.tool(UNDO, can_undo, |this, cx| this.undo(cx), cx))
            .child(self.tool(REDO, can_redo, |this, cx| this.redo(cx), cx))
            .child(self.tool(CUT, selected, act(Action::Cut), cx))
            .child(self.tool(COPY, selected, act(Action::Copy), cx))
            .child(self.tool(PASTE, can_paste, act(Action::Paste), cx))
            .child(self.tool(DELETE, selected, act(Action::Delete), cx))
            .child(self.tool(TRIM, selected, act(Action::Trim), cx))
            .child(self.tool(SILENCE, ready, act(Action::Silence), cx))
            .child(self.menu(
                NORMALIZE,
                ready,
                NORMALIZE_TARGETS,
                None,
                |this, target, cx| this.act(Action::Normalize(target), cx),
                cx,
            ))
            .child(self.tool(REMOVE_DC, ready, act(Action::RemoveDc), cx))
            .child(self.tool(REVERSE, ready, act(Action::Reverse), cx))
            .child(self.tool(FADE_IN, ready, act(Action::FadeIn), cx))
            .child(self.tool(FADE_OUT, ready, act(Action::FadeOut), cx))
            .child(self.menu(
                CURVE,
                open,
                CURVES,
                Some(|this, curve| this.curve == curve),
                |this, curve, cx| {
                    this.curve = curve;
                    cx.notify();
                },
                cx,
            ))
            .child(self.tool(GAIN_UP, ready, act(Action::Gain(GAIN_STEP_DB)), cx))
            .child(self.tool(GAIN_DOWN, ready, act(Action::Gain(-GAIN_STEP_DB)), cx))
            .child(self.tool(INSERT_SILENCE, ready, act(Action::InsertSilence), cx))
            .child(self.menu(
                LOOP,
                ready,
                LOOP_FADES,
                None,
                |this, seconds, cx| this.act(Action::Loop(seconds), cx),
                cx,
            ))
            .child(self.tool(LEARN_NOISE, selected, act(Action::LearnNoise), cx))
            .child(self.tool(REDUCE_NOISE, has_noise, act(Action::ReduceNoise), cx))
            .child(self.noise_knob(cx))
            .child(self.tool(ZOOM_IN, open, |this, cx| this.zoom(ZOOM_FACTOR, cx), cx))
            .child(self.tool(
                ZOOM_OUT,
                open,
                |this, cx| this.zoom(1.0 / ZOOM_FACTOR, cx),
                cx,
            ))
            .child(self.tool(
                ZOOM_SELECTION,
                self.selection.is_some(),
                |this, cx| this.zoom_selection(cx),
                cx,
            ))
            .child(self.tool(ZOOM_FIT, open, |this, cx| this.zoom_fit(cx), cx))
            .child(
                self.tool(
                    SNAP,
                    open,
                    |this, cx| {
                        this.snap = !this.snap;
                        this.snap_selection();
                        cx.notify();
                    },
                    cx,
                )
                .selected(self.snap),
            )
            .child(
                self.tool(record, true, |this, cx| this.toggle_recording(cx), cx)
                    .selected(self.recording),
            )
            .child(self.tool(
                SAVE_TO_PROJECT,
                ready,
                |this, cx| this.save_to_project(cx),
                cx,
            ))
            .child(self.tool(SAVE_AS, ready, |this, cx| this.save_as(cx), cx))
            .child(self.tool(SEND, ready, |this, cx| this.send_to_playlist(cx), cx))
    }

    /// Length, rate, channels and the selection, as text.
    fn info(&self) -> SharedString {
        let Some(file) = &self.file else {
            return SharedString::default();
        };
        let rate = f64::from(file.sample_rate.max(1));
        let seconds = |frames: usize| frames as f64 / rate;
        let mut text = format!(
            "{:.3} s  {} Hz  {} ch  cursor {:.3} s ({})",
            seconds(file.frames),
            file.sample_rate,
            file.channels,
            seconds(self.cursor),
            self.cursor,
        );
        if let Some(range) = self.selection {
            text.push_str(&format!(
                "  selection {:.3}-{:.3} s ({} frames)",
                seconds(range.start),
                seconds(range.end),
                range.len(),
            ));
        }
        text.into()
    }

    /// The samples on screen, when the view is close enough to need them
    /// and no background edit holds them.
    fn fine_view(&self) -> Option<FineView> {
        let doc = self.session.as_ref()?.doc();
        (self.view_frames <= FINE_VIEW_FRAMES)
            .then(|| FineView::of(&doc.planes, self.view_start, self.view_frames))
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
        if self.file.is_none() {
            let text = if self.status.is_empty() {
                SharedString::from(EMPTY)
            } else {
                self.status.clone()
            };
            let record = if self.recording { STOP } else { RECORD };
            return root
                .child(div().flex().child(self.tool(
                    record,
                    true,
                    |this, cx| this.toggle_recording(cx),
                    cx,
                )))
                .child(div().text_sm().text_color(colors.text_muted).child(text))
                .into_any_element();
        }
        let painter = WavePaint {
            peaks: self.peaks.clone(),
            fine: self.fine_view(),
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
