use studio_core::{Channel, Project};
use studio_library::packs;
use studio_plugin::{
    Event, EventKind, NoteEvent, Preset, ProcessBlock, ProcessSetup, ProcessorConfig, ProcessorId,
    Registry, StateBlob, builtin,
};

use super::*;
use crate::{load_project, save_project};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 4_800,
};

fn synth_preset(name: &str) -> Preset {
    let mut config = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    config
        .state
        .set_param(studio_plugin::ParamId(5), Some(1_234.0));
    Preset::new(name, config)
}

fn render(config: &ProcessorConfig) -> Vec<f32> {
    let mut instance = Registry::with_builtins()
        .instantiate(config, &SETUP)
        .unwrap();
    let note = NoteEvent {
        key: 57,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    };
    let events = [Event {
        offset: 0,
        kind: EventKind::NoteOn(note),
    }];
    let silence = vec![0.0; SETUP.max_block_frames];
    let (mut left, mut right) = (silence.clone(), silence.clone());
    let mut block = ProcessBlock {
        frames: SETUP.max_block_frames,
        inputs: [&silence, &silence],
        outputs: [&mut left, &mut right],
        sidechain: None,
        events: &events,
        transport: Default::default(),
    };
    instance.processor.process(&mut block);
    left
}

#[test]
fn a_saved_preset_loads_back_equal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deep/Mine.ospreset");
    let preset = synth_preset("Mine");
    save_preset(&path, &preset).unwrap();
    assert_eq!(load_preset(&path).unwrap(), preset);
    std::fs::write(&path, "{ nope").unwrap();
    assert!(matches!(
        load_preset(&path),
        Err(crate::ProjectError::Preset { .. })
    ));
}

#[test]
fn listing_puts_factory_presets_before_the_users() {
    studio_utils::paths::isolate_config_dir();
    let synth = ProcessorId::new(builtin::SYNTH_ID);
    let path = user_preset_path(&synth, "Zed: my/lead").unwrap();
    assert!(path.ends_with("Zed_ my_lead.ospreset"));
    save_preset(&path, &synth_preset("Zed: my/lead")).unwrap();
    let list = list_presets(&synth);
    let (factory, user): (Vec<_>, Vec<_>) = list
        .iter()
        .partition(|entry| entry.source == PresetSource::Factory);
    assert!(factory.len() >= 4, "{factory:?}");
    assert_eq!(user.len(), 1);
    assert_eq!(user[0].name, "Zed: my/lead");
    assert_eq!(list.last().unwrap().path, path);
    assert!(list_presets(&ProcessorId::new("clap:none")).is_empty());
}

#[test]
fn the_sampler_path_survives_a_project_save_and_plays_the_new_sample() {
    let kick = packs::root().unwrap().join("Drums/Kicks/Kick - Deep.wav");
    let mut config = ProcessorConfig::new(ProcessorId::new(builtin::SAMPLER_ID));
    let default_audio = render(&config);
    config.state.blob = builtin::sample_blob(&kick);
    let mut project = Project::new_default();
    let id = project.allocate_channel_id();
    project
        .channels
        .push(Channel::instrument(id, "Sampler", config));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    save_project(&project, &path).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains(kick.to_str().unwrap()));
    let loaded = load_project(&path).unwrap().project;
    let config = loaded.channel(id).unwrap().processor().unwrap();
    assert_eq!(
        config.state.blob,
        StateBlob(b"pack:/Drums/Kicks/Kick - Deep.wav".to_vec())
    );
    assert_eq!(builtin::sample_name(&config.state.blob), "Kick - Deep.wav");
    let audio = render(config);
    assert!(audio.iter().any(|sample| sample.abs() > 0.01));
    assert_ne!(audio, default_audio);
}

#[test]
fn a_drum_pads_kit_saves_and_loads_as_a_preset() {
    let snare = packs::root()
        .unwrap()
        .join("Drums/Snares/Snare - Bright.wav");
    let mut kit = builtin::PadKit::default();
    kit.set_sample(0, None, &snare).unwrap();
    let mut config = ProcessorConfig::new(ProcessorId::new(builtin::PADS_ID));
    config.state.blob = kit.blob();
    let choke = builtin::pad_param(4, 8);
    config.state.set_param(choke, Some(3.0));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kit.json");
    save_preset(&path, &Preset::new("Kit", config.clone())).unwrap();
    let loaded = load_preset(&path).unwrap().config;
    assert_eq!(loaded.state.param(choke), Some(3.0));
    let restored = builtin::PadKit::from_blob(&loaded.state.blob).unwrap();
    assert_eq!(restored.pad_name(0).as_deref(), Some("Snare - Bright.wav"));
    assert_eq!(restored, kit);
    Registry::with_builtins()
        .instantiate(&loaded, &SETUP)
        .unwrap();
}

#[test]
fn a_user_preset_saves_renames_and_deletes_with_its_favourite() {
    studio_utils::paths::isolate_config_dir();
    let tri = |name: &str| {
        Preset::new(
            name,
            ProcessorConfig::new(ProcessorId::new(builtin::TRIOSC_ID)),
        )
    };
    let config = tri("x").config;
    let tags = vec!["Lead".to_owned(), "bright".to_owned()];
    let (path, preset) = save_user_preset(config, " Rename Me ", &tags).unwrap();
    assert_eq!(preset.name, "Rename Me");
    assert_eq!(preset.tags, ["lead", "bright"]);
    let key = preset_key(&path).unwrap();
    assert!(key.starts_with("user:"), "{key}");
    set_favourite(&key, true).unwrap();
    let triosc = ProcessorId::new(builtin::TRIOSC_ID);
    let listed = |name: &str| {
        list_presets(&triosc)
            .into_iter()
            .find(|entry| entry.name == name)
    };
    let entry = listed("Rename Me").unwrap();
    assert!(entry.favourite);
    assert_eq!(entry.tags, ["lead", "bright"]);

    let renamed = rename_user_preset(&path, "Renamed").unwrap();
    assert!(!path.exists());
    assert_eq!(load_preset(&renamed).unwrap().name, "Renamed");
    assert!(listed("Renamed").unwrap().favourite);
    assert!(listed("Rename Me").is_none());

    let (other, _) = save_user_preset(tri("y").config, "Taken", &[]).unwrap();
    assert!(matches!(
        rename_user_preset(&renamed, "Taken"),
        Err(crate::ProjectError::PresetExists { .. })
    ));
    delete_user_preset(&renamed).unwrap();
    assert!(!renamed.exists());
    let new_key = preset_key(&other).unwrap();
    assert!(!load_favourites().iter().any(|key| key.contains("Renamed")));
    delete_user_preset(&other).unwrap();
    assert!(!load_favourites().contains(&new_key));
}

#[test]
fn only_user_presets_rename_or_delete_and_names_are_checked() {
    studio_utils::paths::isolate_config_dir();
    let dir = tempfile::tempdir().unwrap();
    let outside = dir.path().join("Elsewhere.ospreset");
    save_preset(&outside, &synth_preset("Elsewhere")).unwrap();
    assert!(matches!(
        delete_user_preset(&outside),
        Err(crate::ProjectError::NotUserPreset(_))
    ));
    assert!(outside.exists());
    let factory = studio_library::presets::root()
        .unwrap()
        .join("Instruments/Synth");
    let factory = std::fs::read_dir(factory)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| studio_library::presets::is_preset(path))
        .unwrap();
    assert!(rename_user_preset(&factory, "Mine").is_err());
    assert!(
        preset_key(&factory)
            .unwrap()
            .starts_with("factory:Instruments/Synth/")
    );
    assert!(matches!(
        check_preset_name("   "),
        Err(crate::ProjectError::PresetName(_))
    ));
    assert!(check_preset_name(&"x".repeat(65)).is_err());
}

#[test]
fn factory_entries_carry_palette_tags() {
    let synth = ProcessorId::new(builtin::SYNTH_ID);
    let tagged = list_presets(&synth)
        .into_iter()
        .filter(|entry| entry.source == PresetSource::Factory)
        .find(|entry| !entry.tags.is_empty());
    assert!(tagged.is_some());
}

#[test]
fn a_listed_preset_is_read_again_when_its_file_changes() {
    studio_utils::paths::isolate_config_dir();
    let fm = ProcessorId::new(builtin::FM_ID);
    let config = ProcessorConfig::new(fm.clone());
    let tags_of = |name: &str| {
        list_presets(&fm)
            .into_iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.tags)
    };
    let tag = |tag: &str| [tag.to_owned()];
    let (path, _) = save_user_preset(config.clone(), "Listed", &tag("lead")).unwrap();
    assert_eq!(tags_of("Listed"), Some(tag("lead").to_vec()));
    // The same length, so only the time of the change tells them apart.
    save_user_preset(config, "Listed", &tag("bass")).unwrap();
    assert_eq!(tags_of("Listed"), Some(tag("bass").to_vec()));
    std::fs::write(&path, "{ nope").unwrap();
    assert_eq!(tags_of("Listed"), None);
}

/// Time to list one processor's presets, as each preset arrow does.
/// `cargo test -p studio-project --release --lib list_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn list_timing() {
    const RUNS: usize = 21;
    let ms = |started: std::time::Instant| started.elapsed().as_secs_f64() * 1e3;
    for processor in [
        studio_plugin::builtin::WAVETABLE_ID,
        studio_plugin::builtin::EQ_ID,
    ] {
        let processor = ProcessorId::new(processor);
        let started = std::time::Instant::now();
        let found = list_presets(&processor).len();
        let first = ms(started);
        let mut times: Vec<f64> = (0..RUNS)
            .map(|_| {
                let started = std::time::Instant::now();
                std::hint::black_box(list_presets(&processor));
                ms(started)
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{}: {found} presets, first {first:.2} ms, then {:.2} ms ({:.2} to {:.2})",
            processor.as_str(),
            times[RUNS / 2],
            times[0],
            times[RUNS - 1]
        );
    }
}
