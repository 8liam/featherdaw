use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point};
use studio_core::{Edit, EffectSlot, EffectSlotId, MixerTrackIndex, ProcessorKey};
use studio_plugin::builtin::TIDELINE_ID;
use studio_plugin::builtin::tideline_view::{self as view, Field};
use studio_plugin::{ProcessorConfig, ProcessorId};
use studio_state::AppState;

use super::config::*;
use super::*;

const SLOT: EffectSlotId = EffectSlotId(900);
const KEY: ProcessorKey = ProcessorKey::Effect(SLOT);

/// The editor of a Tideline on insert 1, in a window.
fn open(cx: &mut TestAppContext) -> (Entity<ParamEditor>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        apply(
            Edit::AddEffect {
                track: MixerTrackIndex(1),
                slot: EffectSlot::new(SLOT, ProcessorConfig::new(ProcessorId::new(TIDELINE_ID))),
                index: 0,
            },
            cx,
        );
    });
    cx.run_until_parked();
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(KEY, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn apply(edit: Edit, cx: &mut gpui::App) {
    AppState::global(cx)
        .project
        .clone()
        .update(cx, |store, cx| store.apply(edit, cx))
        .unwrap();
}

fn saved(band: usize, field: Field, cx: &mut VisualTestContext) -> Option<f64> {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.processor(KEY).unwrap();
        config.state.param(view::param_id(band, field))
    })
}

fn undo(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
    cx.run_until_parked();
}

/// Window position of a graph point.
fn at(freq: f64, gain: f64, cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let graph = cx.debug_bounds(GRAPH_ID).unwrap();
    point(
        graph.origin.x + graph.size.width * view::freq_to_x(freq) as f32,
        graph.origin.y + graph.size.height * (1.0 - view::gain_to_y(gain) as f32),
    )
}

#[gpui::test]
fn dragging_a_node_moves_its_band_in_one_undo_step(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    // Band 4 starts at 800 Hz and 0 dB.
    let (from, to) = (at(800.0, 0.0, cx), at(2_000.0, 9.0, cx));
    let none = Modifiers::default();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    assert_eq!(
        saved(3, Field::Frequency, cx),
        None,
        "saved on release only"
    );
    cx.simulate_mouse_up(to, MouseButton::Left, none);
    let freq = saved(3, Field::Frequency, cx).unwrap();
    let gain = saved(3, Field::Gain, cx).unwrap();
    assert!((freq / 2_000.0 - 1.0).abs() < 0.02, "{freq}");
    assert!((gain - 9.0).abs() < 0.2, "{gain}");
    undo(cx);
    assert_eq!(saved(3, Field::Frequency, cx), None);
    assert_eq!(saved(3, Field::Gain, cx), None);
}

#[gpui::test]
fn right_click_switches_a_band_and_a_click_alone_edits_nothing(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    let node = at(350.0, 0.0, cx);
    let none = Modifiers::default();
    cx.simulate_mouse_move(node, None, none);
    cx.simulate_click(node, none);
    assert_eq!(saved(2, Field::Frequency, cx), None);
    cx.simulate_mouse_down(node, MouseButton::Right, none);
    cx.simulate_mouse_up(node, MouseButton::Right, none);
    assert_eq!(saved(2, Field::On, cx), Some(0.0));
    // Away from every node nothing happens.
    let empty = at(350.0, 20.0, cx);
    cx.simulate_mouse_move(empty, None, none);
    cx.simulate_mouse_down(empty, MouseButton::Right, none);
    cx.simulate_mouse_up(empty, MouseButton::Right, none);
    assert_eq!(saved(2, Field::On, cx), Some(0.0));
}

#[gpui::test]
fn a_chip_click_selects_its_band(cx: &mut TestAppContext) {
    let (editor, cx) = open(cx);
    let chip = cx.debug_bounds("tideline-chip-5").unwrap().center();
    cx.simulate_click(chip, Modifiers::default());
    assert_eq!(
        editor.read_with(cx, |editor, _| editor.tideline.selected),
        5
    );
}
