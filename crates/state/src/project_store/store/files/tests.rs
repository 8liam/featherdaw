use std::cell::RefCell;
use std::rc::Rc;

use gpui::TestAppContext;
use studio_core::{Bpm, Edit, SampleRef};

use super::*;
use crate::types::ChangeScope;

#[gpui::test]
async fn save_open_history_and_missing_samples(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.osp");
    studio_utils::paths::isolate_config_dir();
    cx.update(AppState::init_demo);
    let (store, workspace) = cx.update(|cx| {
        let app = AppState::global(cx);
        (app.project.clone(), app.workspace.clone())
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&store, move |_, event, _| {
            recorded.borrow_mut().push(*event);
        })
    });
    assert!(matches!(
        store.update(cx, |store, cx| store.save(None, cx)).await,
        Err(StateError::NoPath)
    ));

    let save = store.update(cx, |store, cx| {
        store
            .apply(Edit::SetTempo { tempo: Bpm(90.0) }, cx)
            .unwrap();
        store.undo_toggle(cx);
        store.save(Some(path.clone()), cx)
    });
    workspace.update(cx, |workspace, _| {
        assert_eq!(workspace.hint.as_ref(), "Undo: Change tempo")
    });
    store.update(cx, |store, cx| {
        store.undo_toggle(cx);
        assert_eq!(store.project().tempo, Bpm(90.0));
    });
    workspace.update(cx, |workspace, _| {
        assert_eq!(workspace.hint.as_ref(), "Redo: Change tempo")
    });
    save.await.unwrap();
    store.update(cx, |store, _| {
        assert!(store.is_dirty());
        assert_eq!(store.path(), Some(path.as_path()));
    });
    assert_ne!(load_project(&path).unwrap().project.tempo, Bpm(90.0));

    store
        .update(cx, |store, cx| {
            let sample = SampleRef {
                id: store.allocate_sample_id(),
                path: dir.path().join("missing.wav"),
                relative_path: None,
            };
            store.apply(Edit::AddSample { sample }, cx).unwrap();
            store.save(None, cx)
        })
        .await
        .unwrap();
    store.update(cx, |store, _| assert!(!store.is_dirty()));
    store
        .update(cx, |store, cx| store.open(path.clone(), cx))
        .await
        .unwrap();
    store.update(cx, |store, _| {
        assert_eq!(store.history_len(), 0);
        assert!(!store.is_dirty());
        assert_eq!(store.project().tempo, Bpm(90.0));
    });
    workspace.update(cx, |workspace, _| {
        assert_eq!(workspace.hint.as_ref(), "Missing samples: 1")
    });
    assert_eq!(
        *events.borrow(),
        vec![
            ProjectEvent::Changed(ChangeScope::Tempo),
            ProjectEvent::Changed(ChangeScope::All),
            ProjectEvent::Changed(ChangeScope::All),
            ProjectEvent::Saved,
            ProjectEvent::Changed(ChangeScope::Samples),
            ProjectEvent::Saved,
            ProjectEvent::Loaded,
        ]
    );
}
