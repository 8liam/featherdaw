use gpui::TestAppContext;
use studio_core::{Channel, ChannelId, Edit, ProcessorKey};
use studio_library::packs;
use studio_plugin::builtin::{DELAY_ID, FILAMENT_ID, SAMPLER_ID, SYNTH_ID, sample_name};
use studio_plugin::{Preset, ProcessorConfig, ProcessorId, StateBlob};
use studio_project::{PresetSource, list_presets, load_preset};
use studio_state::AppState;

use super::*;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

fn add_instrument(id: &str, cx: &mut TestAppContext) -> ChannelId {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let index = store.project().channels.len();
            let channel = store.allocate_channel_id();
            let config = ProcessorConfig::new(ProcessorId::new(id));
            store
                .apply(
                    Edit::AddChannel {
                        channel: Channel::instrument(channel, "Test", config),
                        index,
                    },
                    cx,
                )
                .unwrap();
            channel
        })
    })
}

fn config(key: ProcessorKey, cx: &mut TestAppContext) -> ProcessorConfig {
    cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(key)
            .cloned()
            .unwrap()
    })
}

fn undo(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
}

fn first_factory(id: &str) -> Preset {
    let entry = list_presets(&ProcessorId::new(id))
        .into_iter()
        .find(|entry| entry.source == PresetSource::Factory)
        .unwrap();
    load_preset(&entry.path).unwrap()
}

#[gpui::test]
fn loading_a_preset_is_one_undo_step(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let before = config(key, cx);
    let preset = first_factory(SYNTH_ID);
    cx.update(|cx| apply_to(key, &preset, cx)).unwrap();
    assert_eq!(config(key, cx), preset.config);
    assert_ne!(config(key, cx), before);
    undo(cx);
    assert_eq!(config(key, cx), before);
}

#[gpui::test]
fn a_preset_for_another_processor_is_refused(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let before = config(key, cx);
    let preset = first_factory(DELAY_ID);
    let error = cx.update(|cx| apply_to(key, &preset, cx)).unwrap_err();
    assert!(error.contains(DELAY_ID), "{error}");
    assert_eq!(config(key, cx), before);
}

#[gpui::test]
fn the_browser_adds_an_instrument_or_reuses_the_selected_one(cx: &mut TestAppContext) {
    init(cx);
    let preset = list_presets(&ProcessorId::new(SYNTH_ID)).remove(0);
    let channels = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            AppState::global(cx)
                .project
                .read(cx)
                .project()
                .channels
                .len()
        })
    };
    let start = channels(cx);
    cx.update(|cx| open_in_project(&preset.path, cx)).unwrap();
    assert_eq!(channels(cx), start + 1);
    let added = cx.update(|cx| {
        let app = AppState::global(cx);
        let channel = app.project.read(cx).project().channels.last().unwrap();
        assert_eq!(channel.name, preset.name);
        assert_eq!(
            app.workspace.read(cx).selected_channels.first(),
            Some(&channel.id)
        );
        channel.id
    });
    // The new channel is selected and plays the same processor: apply in place.
    cx.update(|cx| open_in_project(&preset.path, cx)).unwrap();
    assert_eq!(channels(cx), start + 1);
    let key = ProcessorKey::Channel(added);
    assert_eq!(config(key, cx), load_preset(&preset.path).unwrap().config);
    undo(cx);
    undo(cx);
    assert_eq!(channels(cx), start);
    // An effect preset has no instrument channel to land on.
    let delay = list_presets(&ProcessorId::new(DELAY_ID)).remove(0);
    let error = cx
        .update(|cx| open_in_project(&delay.path, cx))
        .unwrap_err();
    assert_eq!(error, EFFECT_NEEDS_SLOT);
    assert_eq!(channels(cx), start);
}

#[gpui::test]
fn load_sample_keeps_the_settings_and_undoes(cx: &mut TestAppContext) {
    init(cx);
    let channel = add_instrument(SAMPLER_ID, cx);
    let key = ProcessorKey::Channel(channel);
    let preset = first_factory(SAMPLER_ID);
    cx.update(|cx| apply_to(key, &preset, cx)).unwrap();
    let with_preset = config(key, cx);
    let kick = packs::root().unwrap().join("Drums/Kicks/Kick - Deep.wav");
    cx.update(|cx| load_sample(key, &kick, cx)).unwrap();
    let loaded = config(key, cx);
    assert_eq!(
        loaded.state.blob,
        StateBlob(b"pack:/Drums/Kicks/Kick - Deep.wav".to_vec())
    );
    assert_eq!(sample_name(&loaded.state.blob), "Kick - Deep.wav");
    assert_eq!(loaded.state.params, with_preset.state.params);
    // The engine rebuilds the processor, which decodes the new file.
    cx.run_until_parked();
    let saved = cx.update(|cx| {
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |engine, _| {
            engine
                .processors_mut()
                .controller_mut(key)
                .and_then(|controller| controller.save_blob())
        })
    });
    assert_eq!(saved, Some(loaded.state.blob.clone()));
    undo(cx);
    assert_eq!(config(key, cx), with_preset);

    let filament = ProcessorKey::Channel(add_instrument(FILAMENT_ID, cx));
    let old = config(filament, cx);
    cx.update(|cx| load_sample(filament, &kick, cx)).unwrap();
    // Nothing changes until the file has been analyzed.
    assert_eq!(config(filament, cx), old);
    let progress = cx.update(|cx| {
        let engine = AppState::global(cx).engine.read(cx);
        assert_eq!(engine.loading(filament), Some(kick.as_path()));
        engine.analysis_progress(&kick)
    });
    assert_eq!(progress, Some(0.0));
    cx.run_until_parked();
    assert!(!cx.update(|cx| AppState::global(cx).engine.read(cx).analyzing()));
    let loaded = config(filament, cx);
    assert_eq!(sample_name(&loaded.state.blob), "Kick - Deep.wav");
    assert_eq!(loaded.state.params.len(), 1, "only Source changed");
    let gone = packs::root().unwrap().join("gone.png");
    cx.update(|cx| load_sample(filament, &gone, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(config(filament, cx), loaded);

    let text = packs::root().unwrap().join("LICENSE.txt");
    let error = cx.update(|cx| load_sample(key, &text, cx)).unwrap_err();
    assert_eq!(error, NOT_AUDIO);
    let synth = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let error = cx.update(|cx| load_sample(synth, &kick, cx)).unwrap_err();
    assert_eq!(error, NOT_A_SAMPLER);
}

#[gpui::test]
fn saving_writes_a_preset_the_list_finds(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let preset = first_factory(SYNTH_ID);
    cx.update(|cx| apply_to(key, &preset, cx)).unwrap();
    let path = studio_project::user_preset_path(&ProcessorId::new(SYNTH_ID), "Saved Test").unwrap();
    let saved = cx.update(|cx| save_from(key, &path, cx)).unwrap();
    assert_eq!(saved.name, "Saved Test");
    assert_eq!(saved.config, preset.config);
    let list = list_presets(&ProcessorId::new(SYNTH_ID));
    assert!(
        list.iter()
            .any(|entry| entry.path == path && entry.source == PresetSource::User)
    );
    assert_eq!(load_preset(&path).unwrap(), saved);
}

#[gpui::test]
fn randomize_changes_the_sound_in_one_undo_step_and_keeps_levels(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let before = config(key, cx);
    cx.update(|cx| randomize(key, studio_plugin::RandomAmount::Wild, cx))
        .unwrap();
    let after = config(key, cx);
    assert_ne!(after, before);
    for param in studio_plugin::builtin_params(&after).unwrap() {
        if studio_plugin::is_level_param(&param) {
            assert_eq!(after.state.param(param.id), None, "{}", param.name);
        }
    }
    undo(cx);
    assert_eq!(config(key, cx), before);
}

#[gpui::test]
fn compare_recall_is_skipped_when_nothing_changes(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let before = config(key, cx);
    let history = |cx: &mut TestAppContext| {
        cx.update(|cx| AppState::global(cx).project.read(cx).history_len())
    };
    let steps = history(cx);
    cx.update(|cx| set_config(key, before.clone(), COMPARE, cx))
        .unwrap();
    assert_eq!(history(cx), steps);
    let preset = first_factory(SYNTH_ID);
    cx.update(|cx| set_config(key, preset.config.clone(), COMPARE, cx))
        .unwrap();
    assert_eq!(config(key, cx), preset.config);
    assert_eq!(history(cx), steps + 1);
}

#[gpui::test]
fn save_user_writes_a_named_tagged_preset(cx: &mut TestAppContext) {
    init(cx);
    let key = ProcessorKey::Channel(add_instrument(SYNTH_ID, cx));
    let tags = ["Pad".to_owned(), " soft ".to_owned()];
    let (path, preset) = cx
        .update(|cx| save_user(key, "Editor Pad", &tags, cx))
        .unwrap();
    assert_eq!(preset.tags, ["pad", "soft"]);
    assert_eq!(load_preset(&path).unwrap(), preset);
    let error = cx.update(|cx| save_user(key, "  ", &tags, cx)).unwrap_err();
    assert!(error.contains("name"), "{error}");
    studio_project::delete_user_preset(&path).unwrap();
}
