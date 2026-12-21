use std::borrow::Cow;

use gpui::TestAppContext;
use studio_core::{Channel, Edit, EditLabel, ProcessorKey};
use studio_plugin::builtin::TRIOSC_ID;
use studio_plugin::{ProcessorConfig, ProcessorId};
use studio_project::{PresetSource, load_preset};
use studio_state::AppState;

use super::compare::Slot;
use super::preset_filter::PresetFilter;
use super::types::ParamEditor;

fn add_triosc(cx: &mut TestAppContext) -> ProcessorKey {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let index = store.project().channels.len();
            let id = store.allocate_channel_id();
            let config = ProcessorConfig::new(ProcessorId::new(TRIOSC_ID));
            store
                .apply(
                    Edit::Batch {
                        label: EditLabel(Cow::Borrowed("Add")),
                        edits: vec![Edit::AddChannel {
                            channel: Channel::instrument(id, "Tri", config),
                            index,
                        }],
                    },
                    cx,
                )
                .unwrap();
            ProcessorKey::Channel(id)
        })
    })
}

#[gpui::test]
fn the_browser_saves_filters_renames_and_deletes(cx: &mut TestAppContext) {
    let key = add_triosc(cx);
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    cx.run_until_parked();
    editor.update_in(cx, |editor, window, cx| {
        editor.toggle_browser(window, cx);
        let browser = editor.browser.as_ref().unwrap();
        assert!(
            browser
                .entries
                .iter()
                .any(|entry| entry.source == PresetSource::Factory)
        );
        editor.open_save_form(window, cx);
        let form = editor.browser.as_ref().unwrap().save.as_ref().unwrap();
        let (name, tags) = (form.name.clone(), form.tags.clone());
        name.update(cx, |input, cx| input.set_value("Browser Tri", window, cx));
        tags.update(cx, |input, cx| input.set_value("glassy, Keys", window, cx));
        editor.commit_save(cx);
    });
    cx.run_until_parked();
    let path = editor.update(cx, |editor, _| {
        let loaded = editor.current.clone().unwrap();
        assert_eq!(loaded.name, "Browser Tri");
        let browser = editor.browser.as_ref().unwrap();
        assert!(browser.save.is_none());
        let saved = browser
            .entries
            .iter()
            .find(|entry| entry.path == loaded.path)
            .unwrap();
        assert_eq!(saved.tags, ["glassy", "keys"]);
        loaded.path
    });
    editor.update(cx, |editor, cx| {
        editor.pick_filter(PresetFilter::Tag("glassy".into()), cx);
        editor.toggle_favourite(&path, true, cx);
        let browser = editor.browser.as_ref().unwrap();
        assert!(
            browser
                .entries
                .iter()
                .any(|entry| entry.path == path && entry.favourite)
        );
        editor.rename_preset(&path, "Browser Tri 2", cx);
    });
    let renamed = editor.update(cx, |editor, _| editor.current.clone().unwrap());
    assert_eq!(renamed.name, "Browser Tri 2");
    assert_eq!(load_preset(&renamed.path).unwrap().name, "Browser Tri 2");
    editor.update(cx, |editor, cx| {
        editor.delete_preset(renamed.path.clone(), cx);
        assert!(renamed.path.exists(), "the first click only asks");
        editor.delete_preset(renamed.path.clone(), cx);
        assert!(editor.current.is_none());
    });
    assert!(!renamed.path.exists());
    // Draw the open browser once.
    cx.run_until_parked();
    editor.update_in(cx, |editor, window, cx| editor.toggle_browser(window, cx));
    editor.update(cx, |editor, _| assert!(editor.browser.is_none()));
}

#[gpui::test]
fn compare_switches_between_two_setups(cx: &mut TestAppContext) {
    let key = add_triosc(cx);
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    cx.run_until_parked();
    let playing = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            AppState::global(cx)
                .project
                .read(cx)
                .project()
                .processor(key)
                .cloned()
                .unwrap()
        })
    };
    let a = playing(cx);
    editor.update(cx, |editor, cx| editor.compare(Slot::B, cx));
    cx.update(|_, cx| crate::presets::randomize(key, studio_plugin::RandomAmount::Wild, cx))
        .unwrap();
    let b = playing(cx);
    assert_ne!(a, b);
    editor.update(cx, |editor, cx| editor.compare(Slot::A, cx));
    assert_eq!(playing(cx), a);
    editor.update(cx, |editor, cx| editor.compare(Slot::B, cx));
    assert_eq!(playing(cx), b);
}
