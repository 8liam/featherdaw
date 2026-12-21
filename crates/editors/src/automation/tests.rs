//! Envelope editor tools against a live project store: each is one undo
//! step.

use gpui::TestAppContext;
use studio_core::{
    Automation, AutomationId, AutomationPoint, AutomationTarget, CurveShape, Edit, Tick,
};
use studio_state::{AppState, ProjectStore};

use super::types::AutomationEditor;

fn points(
    store: &gpui::Entity<ProjectStore>,
    id: AutomationId,
    cx: &mut TestAppContext,
) -> Vec<AutomationPoint> {
    store.read_with(cx, |store, _| {
        store.project().automation(id).unwrap().points.clone()
    })
}

#[gpui::test]
fn every_tool_is_one_undo_step(cx: &mut TestAppContext) {
    let store = cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        AppState::global(cx).project.clone()
    });
    let id = store.update(cx, |store, cx| {
        let id = store.allocate_automation_id();
        let automation = Automation::flat(id, "Tempo", AutomationTarget::Tempo, 0.2, Tick(384));
        let index = store.project().automation.len();
        store
            .apply(Edit::AddAutomation { automation, index }, cx)
            .unwrap();
        id
    });
    let original = points(&store, id, cx);
    let (editor, cx) = cx.add_window_view(|_, cx| AutomationEditor::new(id, cx));

    // LFO over the whole clip.
    editor.update(cx, |editor, cx| editor.apply_lfo(cx));
    let filled = store.read_with(cx, |store, _| {
        store.project().automation(id).unwrap().points.clone()
    });
    assert!(filled.len() > 4, "{filled:?}");
    assert!(filled.iter().all(|point| point.shape == CurveShape::Smooth));

    // Shapes, copy and paste, delete, init: one step each.
    editor.update(cx, |editor, cx| {
        editor.selected = [1, 2].into();
        editor.set_shape(CurveShape::Pulse, cx);
        editor.copy(cx);
        editor.cursor = Tick(500);
        editor.paste(cx);
        editor.delete_selection(cx);
        editor.init_current(cx);
    });
    let init = store.read_with(cx, |store, _| {
        store.project().automation(id).unwrap().points.clone()
    });
    assert_eq!(init.len(), 2, "{init:?}");
    assert!(
        init.iter()
            .all(|point| (point.value - init[0].value).abs() < 1e-6)
    );

    // Copy is no step: shape, paste, delete and init are four.
    for _ in 0..4 {
        store.update(cx, |store, cx| store.undo(cx));
    }
    let undone = store.read_with(cx, |store, _| {
        store.project().automation(id).unwrap().points.clone()
    });
    assert_eq!(undone, filled);
    store.update(cx, |store, cx| store.undo(cx));
    let undone = store.read_with(cx, |store, _| {
        store.project().automation(id).unwrap().points.clone()
    });
    assert_eq!(undone, original);
}
