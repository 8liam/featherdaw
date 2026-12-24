use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{ExternalPaths, FileDropEvent, Modifiers, MouseButton, TestAppContext, point};
use studio_state::LibraryStore;

use super::*;

/// A browser with no starred or recent files. Every test in this process
/// shares one config directory, so the lists another test saved (a sample it
/// previewed lands in Recent) would otherwise add rows above the tree.
fn empty_browser(window: &mut Window, cx: &mut Context<Browser>) -> Browser {
    let mut browser = Browser::new(window, cx);
    browser.lists = BrowserLists::default();
    browser.refresh_rows(cx);
    browser
}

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
        let browser = empty_browser(window, cx);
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
fn search_sits_at_the_bottom_and_tabs_share_one_row(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let (_, cx) = cx.add_window_view(empty_browser);
    cx.simulate_resize(gpui::size(px(210.0), px(1041.0)));
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let title = cx.debug_bounds("browser-title").unwrap();
    let height = cx.update(|_, cx| theme(cx).sizes.docked_title_height);
    assert_eq!(title.size.height, height);
    let tabs = cx.debug_bounds("browser-tabs").unwrap();
    assert_eq!(tabs.top(), title.bottom());
    assert_eq!(tabs.size.height, px(TAB_HEIGHT + 2.0 * TAB_MARGIN));
    let search = cx.debug_bounds("browser-search").unwrap();
    assert_eq!(search.bottom(), px(1041.0));
    assert_eq!(search.size, gpui::size(px(210.0), px(SEARCH_BAR_HEIGHT)));
}

#[gpui::test]
fn arrow_keys_walk_rows_and_open_folders(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(crate::key_bindings());
    });
    let (browser, cx) = cx.add_window_view(|window, cx| {
        let browser = empty_browser(window, cx);
        window.focus(&browser.focus_handle, cx);
        browser
    });
    let first_folder = |browser: &Browser, cx: &App| {
        let index = AppState::global(cx).library.read(cx).index();
        browser.rows.iter().position(|row| {
            row.entry()
                .and_then(|row| index.entry(row.entry))
                .is_some_and(|entry| entry.kind == EntryKind::Folder)
        })
    };
    let folder = cx
        .update(|_, cx| first_folder(browser.read(cx), cx))
        .expect("the bundled packs add a folder");
    for _ in 0..=folder {
        cx.simulate_keystrokes("down");
    }
    let before = cx.update(|_, cx| browser.read(cx).rows.len());
    cx.update(|_, cx| assert_eq!(browser.read(cx).cursor, Some(folder)));
    cx.simulate_keystrokes("right");
    let opened = cx.update(|_, cx| browser.read(cx).rows.len());
    assert!(opened > before);
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| assert_eq!(browser.read(cx).rows.len(), before));
    cx.simulate_keystrokes("up");
    cx.update(|_, cx| {
        let browser = browser.read(cx);
        assert_eq!(browser.cursor_row(), folder.checked_sub(1).or(Some(folder)));
    });
}

#[gpui::test]
fn backspace_steps_back_and_forward_through_visits(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(crate::key_bindings());
    });
    let (browser, cx) = cx.add_window_view(|window, cx| {
        let browser = empty_browser(window, cx);
        window.focus(&browser.focus_handle, cx);
        browser
    });
    // A root folder, and a file nested below it whose folders start closed.
    let (root, nested) = cx.update(|_, cx| {
        let index = AppState::global(cx).library.read(cx).index();
        let root = browser
            .read(cx)
            .rows
            .iter()
            .filter_map(|row| row.entry())
            .find(|row| {
                index
                    .entry(row.entry)
                    .is_some_and(|entry| entry.kind == EntryKind::Folder)
            })
            .map(|row| row.entry)
            .expect("the bundled packs add a folder");
        let nested = (0..)
            .map(studio_library::EntryId)
            .map_while(|id| index.entry(id))
            .find(|entry| entry.kind.is_file() && index.ancestors(entry.id).len() > 1)
            .map(|entry| entry.id)
            .expect("the bundled packs nest files in folders");
        (root, nested)
    });
    browser.update(cx, |browser, cx| {
        browser.visit(root, cx);
        browser.visit(nested, cx);
    });
    cx.simulate_keystrokes("backspace");
    cx.update(|_, cx| assert_eq!(browser.read(cx).selected, Some(root)));
    cx.simulate_keystrokes("secondary-up shift-backspace");
    cx.update(|_, cx| {
        let browser = browser.read(cx);
        assert_eq!(browser.selected, Some(nested));
        let row = browser.cursor.and_then(|ix| browser.rows[ix].entry());
        assert_eq!(row.map(|row| row.entry), Some(nested));
        let path = AppState::global(cx)
            .library
            .read(cx)
            .index()
            .entry(nested)
            .map(|entry| entry.path.clone());
        assert_eq!(browser.history_location(), path.as_deref());
    });
    cx.simulate_keystrokes("shift-backspace");
    cx.update(|_, cx| assert_eq!(browser.read(cx).selected, Some(nested)));
}

#[gpui::test]
fn middle_click_sends_a_sample_to_the_selected_channel(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        cx.bind_keys(crate::key_bindings());
    });
    let (browser, cx) = cx.add_window_view(empty_browser);
    // Open the folders down to the first sample so its row is on screen.
    let (sample, name, path) = cx.update(|_, cx| {
        let index = AppState::global(cx).library.read(cx).index();
        (0..)
            .map(studio_library::EntryId)
            .map_while(|id| index.entry(id))
            .find(|entry| matches!(entry.kind, EntryKind::Audio(_)))
            .map(|entry| (entry.id, entry.name.clone(), entry.path.clone()))
            .expect("the bundled packs hold samples")
    });
    browser.update(cx, |browser, cx| {
        let ancestors = AppState::global(cx)
            .library
            .read(cx)
            .index()
            .ancestors(sample);
        browser.expanded.extend(ancestors);
        browser.refresh_rows(cx);
    });
    cx.run_until_parked();
    // Debug selectors are looked up by `&'static str`; leaking one string in a test is fine.
    let selector: &'static str = format!("browser-row-{name}").leak();
    let row = cx
        .debug_bounds(selector)
        .expect("the sample row is drawn")
        .center();
    cx.simulate_mouse_down(row, MouseButton::Middle, Modifiers::default());
    cx.update(|_, cx| {
        let browser = browser.read(cx);
        assert_eq!(browser.selected, Some(sample));
        assert_eq!(browser.history_location(), Some(path.as_path()));
        assert!(browser.lists.recent.contains(&path));
    });
}

#[gpui::test]
#[ignore = "requires FEATHERDAW_BROWSER_TEST_ROOT and its own config directory"]
fn browser_folder_import_restarts(cx: &mut TestAppContext) {
    let root = PathBuf::from(std::env::var_os("FEATHERDAW_BROWSER_TEST_ROOT").unwrap());
    assert!(root.is_absolute());
    assert_eq!(
        std::env::var_os("FEATHERDAW_CONFIG_DIR").map(PathBuf::from),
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
