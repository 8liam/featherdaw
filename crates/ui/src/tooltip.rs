//! One managed overlay per window, beside the workspace.
use crate::theme::SURFACE_CORNER;
use gpui::base::{ElementExt as _, TooltipOverlay, TooltipRequest};
use gpui::component::{button::Button, kbd::Kbd};
use gpui::{
    Action, AnyView, App, AppContext as _, Bounds, Context, Div, Entity, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Pixels, Render,
    ScrollEvent, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window, WindowId, canvas, div, px,
};
use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_millis(400);
const GRACE: Duration = Duration::from_millis(300);
const ENTER: Duration = Duration::from_millis(120);
/// Key caps are a faint wash of the text color.
const KEY_CAP_ALPHA: f32 = 0.14;
const KEY_CAP_CORNER: f32 = 2.0;

#[derive(Default)]
struct Hosts(HashMap<WindowId, WeakEntity<TooltipHost>>);
impl Global for Hosts {}

/// Mount once around the window's content.
pub struct TooltipHost {
    content: AnyView,
    overlay: Entity<TooltipOverlay>,
    owner: Option<Bounds<Pixels>>,
    shown: Rc<Cell<bool>>,
    left: Option<Instant>,
}

impl TooltipHost {
    /// Wraps `content`, with the tooltip above it.
    pub fn mount(content: impl Into<AnyView>, window: &Window, cx: &mut App) -> Entity<Self> {
        let id = window.window_handle().window_id();
        cx.new(|cx| {
            let weak = cx.weak_entity();
            cx.default_global::<Hosts>().0.insert(id, weak);
            cx.on_release(move |_, cx| {
                cx.default_global::<Hosts>().0.remove(&id);
            })
            .detach();
            Self {
                content: content.into(),
                overlay: cx.new(|_| {
                    TooltipOverlay::new().render_with(|view, _, _, _| view.into_any_element())
                }),
                owner: None,
                shown: Rc::default(),
                left: None,
            }
        })
    }

    fn hide(&mut self, cx: &mut App) {
        if self.owner.take().is_some() {
            self.overlay.update(cx, |overlay, cx| overlay.hide(cx));
            if self.shown.replace(false) {
                self.left = Some(cx.background_executor().now());
            }
        }
    }

    fn hover(
        &mut self,
        over: bool,
        bounds: Bounds<Pixels>,
        tip: &Tip,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !over {
            if self.owner == Some(bounds) {
                self.hide(cx);
            }
            return;
        }
        self.hide(cx);
        let warm = self
            .left
            .is_some_and(|t| cx.background_executor().now().duration_since(t) < GRACE);
        self.owner = Some(bounds);
        let shown = self.shown.clone();
        let tip = tip.clone();
        // The base overlay can rebuild its content on unrelated window draws.
        let view = std::cell::OnceCell::new();
        let request = TooltipRequest::new(bounds, move |_, cx| {
            shown.set(true);
            view.get_or_init(|| {
                cx.new(|cx| Popup {
                    tip: tip.clone(),
                    start: (!warm).then(|| cx.background_executor().now()),
                })
            })
            .clone()
            .into()
        })
        .with_show_delay(if warm { Duration::ZERO } else { WAIT });
        self.overlay
            .update(cx, |overlay, cx| overlay.request_show(request, window, cx));
    }
}

impl Render for TooltipHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.weak_entity();
        div()
            .size_full()
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.hide(cx)))
            .capture_key_down(cx.listener(|this, _, _, cx| this.hide(cx)))
            // Not cached: gpui redraws every cached view inside a cached view
            // that changed, so one moving meter would redraw the whole window.
            .child(self.content.clone())
            .child(self.overlay.clone())
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        window.on_mouse_event::<ScrollEvent>(move |_, phase, _, cx| {
                            if phase.capture() {
                                let _ = host.update(cx, |this, cx| this.hide(cx));
                            }
                        });
                    },
                )
                .absolute(),
            )
    }
}

#[derive(Clone)]
struct Tip {
    name: SharedString,
    action: Option<Rc<dyn Action>>,
}

/// Shared hover behavior for GPUI controls.
pub trait TooltipExt: Sized {
    /// A one-line name.
    fn tip(self, name: impl Into<SharedString>) -> Self {
        self.action_tip(name, None)
    }
    /// Look up the current binding when shown.
    fn action_tip(self, name: impl Into<SharedString>, action: Option<Rc<dyn Action>>) -> Self;
}

fn listener(bounds: Rc<Cell<Bounds<Pixels>>>, tip: Tip) -> impl Fn(&bool, &mut Window, &mut App) {
    move |over, window, cx| {
        let id = window.window_handle().window_id();
        if let Some(host) = cx
            .try_global::<Hosts>()
            .and_then(|h| h.0.get(&id))
            .and_then(WeakEntity::upgrade)
        {
            host.update(cx, |this, cx| {
                this.hover(*over, bounds.get(), &tip, window, cx)
            });
        }
    }
}

impl TooltipExt for Stateful<Div> {
    fn action_tip(self, name: impl Into<SharedString>, action: Option<Rc<dyn Action>>) -> Self {
        let name = name.into();
        let bounds = Rc::new(Cell::default());
        let hover = listener(
            bounds.clone(),
            Tip {
                name: name.clone(),
                action,
            },
        );
        self.aria_label(name)
            .on_prepaint(move |b, _, _| bounds.set(b))
            .on_hover(hover)
    }
}
impl TooltipExt for Button {
    fn action_tip(self, name: impl Into<SharedString>, action: Option<Rc<dyn Action>>) -> Self {
        let name = name.into();
        let bounds = Rc::new(Cell::default());
        let hover = listener(
            bounds.clone(),
            Tip {
                name: name.clone(),
                action,
            },
        );
        self.accessibility_label(name)
            .on_prepaint(move |b, _, _| bounds.set(b))
            .on_hover(hover)
    }
}

/// The key for `action` where the focus is. Shortcuts are bound to key
/// contexts, so a lookup without the focused element finds none.
fn shortcut(action: &dyn Action, window: &Window, cx: &App) -> Option<KeyBinding> {
    let focus = window.focused(cx)?;
    window.highest_precedence_binding_for_action_in(action, &focus)
}

struct Popup {
    tip: Tip,
    start: Option<Instant>,
}
impl Render for Popup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme(cx).colors;
        // Light surfaces would lose a light tooltip, so it inverts there.
        let (face, ink, border) = if colors.background.l > colors.text.l {
            (colors.text, colors.background, colors.text)
        } else {
            (colors.tool_face, colors.text, colors.border)
        };
        let mut progress = 1.;
        if let Some(start) = self.start {
            let elapsed = cx.background_executor().now().duration_since(start);
            if !cx.reduce_motion() && elapsed < ENTER {
                progress = 1. - (1. - elapsed.as_secs_f32() / ENTER.as_secs_f32()).powi(3);
                window.request_animation_frame();
            } else {
                self.start = None;
            }
        }
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .text_color(ink)
            .bg(face)
            .border_1()
            .border_color(border)
            .rounded(px(SURFACE_CORNER))
            .px(px(8.))
            .py(px(6.))
            .shadow_md()
            .child(self.tip.name.clone());
        if let Some(binding) = self
            .tip
            .action
            .as_deref()
            .and_then(|a| shortcut(a, window, cx))
        {
            let mut keys = div().flex().gap(px(3.)).text_size(px(11.));
            for stroke in binding.keystrokes() {
                let formatted = Kbd::format(&gpui::Keystroke {
                    modifiers: *stroke.modifiers(),
                    key: stroke.key().into(),
                    key_char: None,
                });
                for key in formatted
                    .split_inclusive(['⌃', '⌥', '⇧', '⌘'])
                    .flat_map(|s| s.split('+'))
                    .filter(|s| !s.is_empty())
                {
                    keys = keys.child(
                        div()
                            .rounded(px(KEY_CAP_CORNER))
                            .bg(ink.opacity(KEY_CAP_ALPHA))
                            .px(px(5.))
                            .py(px(2.))
                            .child(key.to_owned()),
                    );
                }
            }
            row = row.child(keys);
        }
        div()
            .opacity(progress)
            .relative()
            .top(px((progress - 1.) * 4.))
            .child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext, point};
    struct Counted(Rc<Cell<usize>>);
    impl Render for Counted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div()
        }
    }
    struct Parent(Entity<Counted>, gpui::FocusHandle);
    impl Render for Parent {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .track_focus(&self.1)
                .child(self.0.clone().cached(Default::default()))
                .child(div().id("first").size(px(30.)).tip("First"))
                .child(Button::new("second").size(px(30.)).tip("Second"))
        }
    }
    gpui::actions!(tooltip_test, [Demo]);
    struct Focused(gpui::FocusHandle);
    impl Render for Focused {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().key_context("Demo").track_focus(&self.0)
        }
    }

    #[gpui::test]
    fn finds_a_shortcut_bound_to_the_focused_context(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys([KeyBinding::new("f5", Demo, Some("Demo"))]));
        let (_, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Focused(focus)
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let found = shortcut(&Demo, window, cx).expect("a binding");
            assert_eq!(found.keystrokes()[0].key(), "f5");
        });
    }

    #[gpui::test]
    fn a_changed_parent_keeps_its_cached_views(cx: &mut TestAppContext) {
        let renders = Rc::new(Cell::new(0));
        let slot = Rc::new(std::cell::RefCell::new(None));
        let built = slot.clone();
        let count = renders.clone();
        let (_, cx) = cx.add_window_view(move |window, cx| {
            gpui::init(cx);
            crate::init(cx);
            let focus = cx.focus_handle();
            let counted = cx.new(|_| Counted(count));
            let parent = cx.new(|_| Parent(counted, focus));
            *built.borrow_mut() = Some(parent.clone());
            let host = TooltipHost::mount(parent, window, cx);
            gpui::base::Root::new(host, window, cx)
        });
        cx.run_until_parked();
        let before = renders.get();
        let parent = slot.borrow_mut().take().expect("the window was built");
        parent.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(renders.get(), before);
    }

    fn shown(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| {
            let host = cx.global::<Hosts>().0[&window.window_handle().window_id()]
                .upgrade()
                .unwrap();
            host.read(cx).shown.get()
        })
    }

    fn frame(cx: &mut VisualTestContext, delta: Duration) -> usize {
        cx.executor().advance_clock(delta);
        cx.run_until_parked();
        cx.update(|window, cx| {
            // Deliver callbacks queued by the previous draw before counting
            // requests made by this frame.
            window.simulate_next_frame(cx);
            let _ = window.draw(cx);
            window.simulate_next_frame(cx)
        })
    }
    #[gpui::test]
    fn animation_is_bounded_and_skips_cached_views(cx: &mut TestAppContext) {
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|window, cx| {
            gpui::init(cx);
            crate::init(cx);
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let counted = cx.new(|_| Counted(renders.clone()));
            let parent = cx.new(|_| Parent(counted, focus));
            let host = TooltipHost::mount(parent, window, cx);
            gpui::base::Root::new(host, window, cx)
        });
        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Default::default());
        frame(cx, Duration::ZERO);
        let before = renders.get();
        assert_eq!(frame(cx, WAIT - Duration::from_millis(1)), 0);
        assert!(!shown(cx));
        assert!(frame(cx, Duration::from_millis(1)) > 0);
        assert!(shown(cx));
        assert!(frame(cx, ENTER / 2) > 0);
        assert_eq!(frame(cx, ENTER / 2), 0);
        assert_eq!(frame(cx, Duration::from_secs(1)), 0);
        assert_eq!(renders.get(), before);
        cx.simulate_mouse_move(point(px(45.), px(10.)), None, Default::default());
        assert_eq!(frame(cx, Duration::ZERO), 0);
        assert!(shown(cx));
        assert_eq!(frame(cx, WAIT), 0);
        cx.simulate_mouse_move(point(px(100.), px(100.)), None, Default::default());
        assert!(!shown(cx));
        frame(cx, GRACE);
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Default::default());
        assert!(!shown(cx));
        assert_eq!(frame(cx, WAIT), 0);
        assert!(shown(cx));
        cx.simulate_keystrokes("escape");
        assert!(!shown(cx));
        cx.simulate_mouse_move(point(px(45.), px(10.)), None, Default::default());
        frame(cx, Duration::ZERO);
        assert!(shown(cx));
        cx.simulate_event(ScrollEvent {
            position: point(px(45.), px(10.)),
            ..Default::default()
        });
        assert!(!shown(cx));
        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Default::default());
        frame(cx, Duration::ZERO);
        assert!(shown(cx));
        cx.simulate_click(point(px(10.), px(10.)), Default::default());
        assert!(!shown(cx));
    }
}
