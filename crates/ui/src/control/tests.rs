use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding, Modifiers,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::component::adjusted;
use super::config::{COARSE_STEP, FINE_DIVISOR, VALUE_STEP};
use super::*;
use crate::{Fader, Knob, Lcd};

gpui::actions!(control_test, [PanelKey]);

#[derive(Default)]
struct Log {
    clicks: Cell<u32>,
    panel_keys: Cell<u32>,
    knob: Cell<f32>,
    fader: Cell<f32>,
    steps: RefCell<Vec<i32>>,
}

/// A panel whose shortcuts use the keys that also drive controls.
struct Panel {
    focus: FocusHandle,
    log: Rc<Log>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = || self.log.clone();
        let (keys, click, button_click, knob, fader, steps) =
            (log(), log(), log(), log(), log(), log());
        div()
            .key_context("Panel")
            .track_focus(&self.focus)
            .on_action(move |_: &PanelKey, _, _| keys.panel_keys.set(keys.panel_keys.get() + 1))
            .on_action(|_: &FocusNextControl, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPreviousControl, window, cx| window.focus_prev(cx))
            .child(
                div()
                    .id("toggle")
                    .debug_selector(|| "toggle".into())
                    .size(px(20.0))
                    .control(Role::Button, cx)
                    .on_click(move |_, _, _| click.clicks.set(click.clicks.get() + 1)),
            )
            .child(button("button").on_click(move |_, _, _| {
                button_click.clicks.set(button_click.clicks.get() + 1);
            }))
            .child(
                Knob::new("knob", self.log.knob.get())
                    .default_value(0.5)
                    .on_commit(move |value, _, _| knob.knob.set(value)),
            )
            .child(
                Fader::new("fader", self.log.fader.get())
                    .on_commit(move |value, _, _| fader.fader.set(value)),
            )
            .child(
                Lcd::new("field", "1".into())
                    .on_step(move |delta, _, _| steps.steps.borrow_mut().push(delta)),
            )
    }
}

fn panel(cx: &mut TestAppContext) -> (Rc<Log>, FocusHandle, &mut VisualTestContext) {
    let log = Rc::new(Log::default());
    cx.update(|cx| {
        gpui::init(cx);
        crate::init(cx);
        for key in ["enter", "space", "up", "home", "tab"] {
            cx.bind_keys([KeyBinding::new(key, PanelKey, Some("Panel"))]);
        }
        cx.bind_keys(key_bindings());
    });
    let shared = log.clone();
    let (view, cx) = cx.add_window_view(|_, cx| Panel {
        focus: cx.focus_handle(),
        log: shared,
    });
    let focus = view.read_with(cx, |panel, _| panel.focus.clone());
    cx.update(|window, cx| window.focus(&focus, cx));
    cx.run_until_parked();
    (log, focus, cx)
}

/// Presses and releases keys; a control reacts to the release.
fn press(keys: &'static str, cx: &mut VisualTestContext) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
    }
}

fn focus_control(steps: usize, cx: &mut VisualTestContext) {
    for _ in 0..steps {
        cx.update(|window, cx| window.focus_next(cx));
    }
    cx.run_until_parked();
}

#[gpui::test]
fn a_focused_control_takes_enter_and_space_from_the_panel(cx: &mut TestAppContext) {
    let (log, _, cx) = panel(cx);
    press("enter space", cx);
    assert_eq!((log.panel_keys.get(), log.clicks.get()), (2, 0));
    focus_control(1, cx);
    assert!(cx.update(|window, _| control_focused(window)));
    press("enter space", cx);
    assert_eq!((log.panel_keys.get(), log.clicks.get()), (2, 2), "div");
    press("tab", cx);
    press("enter space", cx);
    assert_eq!((log.panel_keys.get(), log.clicks.get()), (2, 4), "button");
    press("shift-tab enter", cx);
    assert_eq!((log.panel_keys.get(), log.clicks.get()), (2, 5), "back");
}

#[gpui::test]
fn a_mouse_click_leaves_the_focus_with_the_panel(cx: &mut TestAppContext) {
    let (log, focus, cx) = panel(cx);
    let at = cx.debug_bounds("toggle").unwrap().center();
    cx.simulate_click(at, gpui::Modifiers::default());
    assert_eq!(log.clicks.get(), 1);
    assert!(cx.update(|window, _| focus.is_focused(window)));
}

#[gpui::test]
fn arrow_keys_change_knobs_faders_and_fields(cx: &mut TestAppContext) {
    let (log, _, cx) = panel(cx);
    focus_control(3, cx);
    let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} is not {b}");
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    close(log.knob.get(), VALUE_STEP);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-right");
    close(log.knob.get(), VALUE_STEP + VALUE_STEP / FINE_DIVISOR);
    cx.simulate_keystrokes("home");
    close(log.knob.get(), 0.5);
    focus_control(1, cx);
    cx.simulate_keystrokes("pageup");
    close(log.fader.get(), COARSE_STEP);
    focus_control(1, cx);
    cx.simulate_keystrokes("up down pageup shift-left home");
    assert_eq!(*log.steps.borrow(), [1, -1, 10, -1]);
    assert_eq!(log.panel_keys.get(), 0);
    // Space has nothing to press on a value, so the panel keeps it.
    cx.simulate_keystrokes("space enter");
    assert_eq!(log.panel_keys.get(), 1);
}

#[test]
fn a_value_with_few_settings_moves_a_whole_setting() {
    let third = 1.0 / 3.0;
    for change in [
        AdjustValue::Fine(1),
        AdjustValue::Step(1),
        AdjustValue::Coarse(1),
    ] {
        assert_eq!(adjusted(change, 0.0, 0.0, third), third);
    }
    assert_eq!(adjusted(AdjustValue::Coarse(-1), 0.05, 0.0, 0.0), 0.0);
    assert_eq!(adjusted(AdjustValue::Reset, 0.05, 0.7, 0.0), 0.7);
}

/// Two values on a page that scrolls, one of which leaves it the wheel.
struct Page {
    log: Rc<Log>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (scrolled, knob, fader) = (self.log.clone(), self.log.clone(), self.log.clone());
        div()
            .on_scroll(move |_, _, _| scrolled.clicks.set(scrolled.clicks.get() + 1))
            .child(
                div().debug_selector(|| "knob".into()).size(px(40.0)).child(
                    Knob::new("knob", self.log.knob.get())
                        .on_scrolled_page()
                        .on_commit(move |value, _, _| knob.knob.set(value)),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "fader".into())
                    .size(px(40.0))
                    .child(
                        Fader::new("fader", self.log.fader.get())
                            .on_commit(move |value, _, _| fader.fader.set(value)),
                    ),
            )
    }
}

#[gpui::test]
fn the_wheel_scrolls_a_page_past_its_knobs(cx: &mut TestAppContext) {
    let log = Rc::new(Log::default());
    cx.update(|cx| {
        gpui::init(cx);
        crate::init(cx);
    });
    let shared = log.clone();
    let (_, cx) = cx.add_window_view(|_, _| Page { log: shared });
    cx.run_until_parked();
    let wheel = |over: &'static str, modifiers: Modifiers, cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(over).unwrap();
        cx.simulate_event(gpui::ScrollEvent {
            position: bounds.origin + gpui::point(px(10.0), px(10.0)),
            delta: gpui::ScrollDelta::Lines(gpui::point(0.0, 1.0)),
            modifiers,
            ..Default::default()
        });
        cx.run_until_parked();
    };
    let plain = Modifiers::default();
    wheel("knob", plain, cx);
    assert_eq!((log.knob.get(), log.clicks.get()), (0.0, 1), "page scrolls");
    wheel("knob", Modifiers::alt(), cx);
    assert!(log.knob.get() > 0.0, "a modifier turns the knob");
    assert_eq!(log.clicks.get(), 1);

    log.knob.set(0.0);
    cx.update(|window, cx| {
        window.refresh();
        window.focus_next(cx);
    });
    cx.run_until_parked();
    wheel("knob", plain, cx);
    assert!(log.knob.get() > 0.0, "a focused knob turns");

    // A control off a scrolled page keeps the wheel.
    wheel("fader", plain, cx);
    assert!(log.fader.get() > 0.0);
    assert_eq!(log.clicks.get(), 1);
}
