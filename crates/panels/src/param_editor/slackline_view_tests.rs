#![allow(clippy::panic, reason = "test")]

use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, px};
use studio_core::{Edit, EffectSlot, EffectSlotId, MixerTrackIndex, ProcessorKey};
use studio_plugin::builtin::SLACKLINE_ID;
use studio_plugin::builtin::slackline::{Lane, SlacklineBank, TIME_SLOT_PARAM, VOLUME_SLOT_PARAM};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};
use studio_state::AppState;

use super::config::{CURVE_BEND_TRAVEL, CURVE_INSET, CURVE_PLOT_ID, SLOT_CELL_ID};
use super::types::ParamEditor;

fn add_slackline(cx: &mut TestAppContext) -> EffectSlotId {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let id = store.allocate_effect_slot_id();
            let config = ProcessorConfig::new(ProcessorId::new(SLACKLINE_ID));
            store
                .apply(
                    Edit::AddEffect {
                        track: MixerTrackIndex(1),
                        index: 0,
                        slot: EffectSlot::new(id, config),
                    },
                    cx,
                )
                .unwrap();
            id
        })
    })
}

fn config(key: ProcessorKey, cx: &mut VisualTestContext) -> ProcessorConfig {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project.processor(key).unwrap().clone()
    })
}

fn curve(key: ProcessorKey, lane: Lane, slot: usize, cx: &mut VisualTestContext) -> Vec<[f32; 3]> {
    let blob = config(key, cx).state.blob;
    SlacklineBank::from_blob(&blob).unwrap().slots(lane)[slot].clone()
}

/// Where `[x, y]` of the curve is on screen.
fn at(plot: Bounds<Pixels>, [x, y]: [f32; 2]) -> Point<Pixels> {
    // The canvas sits inside the plot's one pixel border.
    let inset = CURVE_INSET + 1.0;
    let width = f32::from(plot.size.width) - 2.0 * inset;
    let height = f32::from(plot.size.height) - 2.0 * inset;
    Point::new(
        plot.origin.x + px(inset + width * x),
        plot.origin.y + px(inset + height * (1.0 - y)),
    )
}

fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
    let plain = Modifiers::default();
    cx.simulate_mouse_down(from, MouseButton::Left, plain);
    cx.simulate_mouse_move(to, MouseButton::Left, plain);
    cx.simulate_mouse_up(to, MouseButton::Left, plain);
}

#[gpui::test]
fn curves_are_drawn_bent_and_cleared_with_the_mouse(cx: &mut TestAppContext) {
    let key = ProcessorKey::Effect(add_slackline(cx));
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    cx.run_until_parked();
    let plot = cx.debug_bounds(CURVE_PLOT_ID).unwrap();

    // A press adds a point on the 1/16 grid and the drag moves it.
    drag(at(plot, [0.26, 0.8]), at(plot, [0.51, 0.49]), cx);
    let straight = [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
    let drawn = [straight[0], [0.5, 0.5, 0.0], straight[1]];
    assert_eq!(curve(key, Lane::Time, 0, cx), drawn);

    // The square in the middle of the falling first half bends it.
    let handle = at(plot, [0.25, 0.75]);
    let down = Point::new(handle.x, handle.y + px(CURVE_BEND_TRAVEL / 2.0));
    drag(handle, down, cx);
    let tension = curve(key, Lane::Time, 0, cx)[1][2];
    assert!((tension + 0.5).abs() < 1.0e-3, "{tension}");

    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    cx.simulate_click(at(plot, [0.5, 0.5]), alt);
    assert_eq!(curve(key, Lane::Time, 0, cx), straight);
    // Back at the factory curve, the blob is empty again.
    assert!(config(key, cx).state.blob.0.is_empty());

    // One drag is one undo step.
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
    assert_eq!(curve(key, Lane::Time, 0, cx)[1][..2], [0.5, 0.5]);
    editor.update(cx, |editor, _| editor.slackline.lane = Lane::Volume);
}

#[gpui::test]
fn the_slot_bank_picks_the_slot_of_the_shown_envelope(cx: &mut TestAppContext) {
    let key = ProcessorKey::Effect(add_slackline(cx));
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    cx.run_until_parked();
    let last = Box::leak(format!("{SLOT_CELL_ID}-35").into_boxed_str());
    let cell = cx.debug_bounds(last).unwrap().center();
    cx.simulate_click(cell, Modifiers::default());
    let slot = |param: u32, cx: &mut VisualTestContext| config(key, cx).state.param(ParamId(param));
    assert_eq!(slot(TIME_SLOT_PARAM, cx), Some(35.0));
    assert_eq!(slot(VOLUME_SLOT_PARAM, cx), None);

    editor.update(cx, |editor, cx| {
        editor.slackline.lane = Lane::Volume;
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_click(cell, Modifiers::default());
    assert_eq!(slot(VOLUME_SLOT_PARAM, cx), Some(35.0));

    // Drawing changes the volume slot, whose height does not snap.
    let plot = cx.debug_bounds(CURVE_PLOT_ID).unwrap();
    cx.simulate_click(at(plot, [0.25, 0.33]), Modifiers::default());
    let point = curve(key, Lane::Volume, 35, cx)[1];
    assert_eq!(point[0], 0.25);
    assert!((point[1] - 0.33).abs() < 0.01, "{point:?}");
}
