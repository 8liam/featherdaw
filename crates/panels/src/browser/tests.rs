use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{ExternalPaths, FileDropEvent, Modifiers, TestAppContext, point};
use studio_state::LibraryStore;

use super::*;

#[gpui::test]
fn browser_search_keeps_text_input_shortcuts(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(crate::key_bindings());
    });
    let (browser, cx) = cx.add_window_view(|window, cx| {
        let browser = Browser::new(window, cx);
        window.focus(&browser.focus_handle, cx);
        browser
    });
    cx.simulate_keystrokes("secondary-f 1 f l shift-down");
    cx.update(|window, cx| {
        let browser = browser.read(cx);
        assert!(browser.search.read(cx).focus_handle(cx).is_focused(window));
        assert_eq!(browser.query.text, "1fl");
        assert!(browser.selected.is_none());
        assert!(!AppState::global(cx).project.read(cx).project().channels[0].muted);
    });
}

#[gpui::test]
#[ignore = "requires OPENSTUDIO_BROWSER_TEST_ROOT and its own config directory"]
fn browser_folder_import_restarts(cx: &mut TestAppContext) {
    let root = PathBuf::from(std::env::var_os("OPENSTUDIO_BROWSER_TEST_ROOT").unwrap());
    assert!(root.is_absolute());
    assert_eq!(
        std::env::var_os("OPENSTUDIO_CONFIG_DIR").map(PathBuf::from),
        Some(root.join("config"))
    );
    let picked = root.join("Picked");
    let dropped = root.join("Dropped");
    fs::create_dir_all(&picked).unwrap();
    fs::create_dir_all(&dropped).unwrap();
    fs::write(picked.join("kick.wav"), []).unwrap();
    let audio_file = dropped.join("imported-snare.wav");
    fs::write(&audio_file, []).unwrap();

    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(super::super::actions::key_bindings());
    });
    let (browser, cx) = cx.add_window_view(Browser::new);
    cx.run_until_parked();
    // The top-right button opens the native directory picker.
    let button = cx.debug_bounds("add-folder-button").unwrap().center();
    cx.simulate_mouse_move(button, None, Modifiers::default());
    cx.simulate_click(button, Modifiers::default());
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && options.multiple && !options.files);
        Some(vec![picked.clone()])
    });
    cx.run_until_parked();

    let position = point(px(75.0), px(140.0));
    cx.simulate_event(FileDropEvent::Entered {
        position,
        paths: ExternalPaths([dropped.clone(), audio_file].into_iter().collect()),
    });
    cx.simulate_event(FileDropEvent::Pending { position });
    cx.simulate_event(FileDropEvent::Submit { position });
    cx.simulate_event(FileDropEvent::Ended);

    let executor = cx.executor();
    for _ in 0..10 {
        executor.advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("secondary-f imported enter f3");
    cx.update(|_, cx| {
        let browser = browser.read(cx);
        assert_eq!(browser.query.text, "imported");
        assert_eq!(browser.rows.len(), 1);
        assert!(browser.selected.is_some());
        let persisted = cx.new(LibraryStore::new);
        assert_eq!(
            persisted
                .read(cx)
                .folders()
                .iter()
                .map(|folder| folder.path.clone())
                .collect::<Vec<_>>(),
            [
                picked.canonicalize().unwrap(),
                dropped.canonicalize().unwrap()
            ]
        );
    });
}
