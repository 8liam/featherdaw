//! A sandboxed plugin plays, saves, crashes and comes back, in a real helper
//! process.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]
#![allow(dead_code, reason = "the helper uses the rest of the support module")]

mod support;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use studio_core::{EffectSlot, EngineCommand, ProcessorKey, Project};
use studio_host_common::{PluginFormat, TypedKey, listen_to_typing, set_piano_keys};
use studio_hosting::{CatalogEntry, PluginCatalog, Sandbox, registry_with_plugins};
use studio_plugin::{
    Event, EventKind, NoteEvent, NoteGlide, ParamId, PluginError, ProcessBlock, ProcessSetup,
    Processor, ProcessorConfig, ProcessorInstance, Registry, SandboxStatus, StateBlob,
    TransportInfo,
};
use studio_project::ProcessorHost;
use support::*;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const FRAMES: usize = 64;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 256,
};
/// Longer than any wait in the sandbox except a hang.
const SOON: Duration = Duration::from_secs(20);

fn registry(by_default: bool) -> Registry {
    let catalog = PluginCatalog {
        entries: vec![CatalogEntry {
            format: PluginFormat::Clap,
            path: PathBuf::new(),
            modified: 0,
            result: Ok(vec![descriptor()]),
        }],
    };
    let sandbox = Sandbox {
        helper: env!("CARGO_BIN_EXE_sandbox-test-helper").into(),
        by_default,
    };
    registry_with_plugins(&catalog, Some(&sandbox))
}

fn config() -> ProcessorConfig {
    ProcessorConfig {
        sandbox: Some(true),
        ..ProcessorConfig::new(descriptor().processor_id())
    }
}

fn create(config: &ProcessorConfig) -> ProcessorInstance {
    let mut instance = registry(false).instantiate(config, &SETUP).unwrap();
    // Shared runners stall for longer than a block; only the deadline tests
    // render in real time.
    instance.processor.set_offline();
    instance
}

/// One block of 0.25 through the processor; returns the first left sample.
fn play(processor: &mut dyn Processor, events: &[Event]) -> f32 {
    let input = [0.25; FRAMES];
    let (mut left, mut right) = ([9.0; FRAMES], [9.0; FRAMES]);
    let mut block = ProcessBlock {
        frames: FRAMES,
        inputs: [&input, &input],
        outputs: [&mut left, &mut right],
        sidechain: None,
        events,
        transport: TransportInfo::default(),
    };
    assert_no_alloc(|| processor.process(&mut block));
    assert_eq!(left, right);
    left[FRAMES - 1]
}

fn at_start(kind: EventKind) -> Event {
    Event { offset: 0, kind }
}

fn set(id: ParamId, value: f64) -> Event {
    at_start(EventKind::Param { id, value })
}

fn note() -> NoteEvent {
    NoteEvent {
        key: 60,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: NoteGlide::Off,
        fine_pitch: 0.0,
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < SOON, "no {what} in time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn crashed(instance: &ProcessorInstance) -> bool {
    matches!(instance.controller.sandbox(), SandboxStatus::Crashed { .. })
}

#[test]
fn plays_notes_and_parameters_without_latency() {
    let mut config = config();
    config.state.set_param(GAIN, Some(2.0));
    let mut instance = create(&config);
    assert_eq!(instance.controller.sandbox(), SandboxStatus::Running);
    let processor = instance.processor.as_mut();
    assert!(processor.realtime_safe() && processor.accepts_notes());
    assert_eq!(processor.latency(), LATENCY, "only the plugin's own");
    assert_eq!(play(processor, &[]), 0.5, "the same block comes back");
    let on = at_start(EventKind::NoteOn(note()));
    assert_eq!(play(processor, &[on, set(GAIN, 0.0)]), NOTE_LEVEL);
    processor.set_param(GAIN, 1.0);
    let off = at_start(EventKind::NoteOff(note()));
    assert_eq!(play(processor, &[off]), 0.25);
    play(processor, &[on]);
    processor.reset();
    assert_eq!(play(processor, &[]), 0.25);
    for _ in 0..1000 {
        assert_eq!(play(processor, &[]), 0.25);
    }
    assert_eq!(
        play(processor, &[set(COMMAND, COMMAND_PRINT)]),
        0.25,
        "printing does not break the channels"
    );
    assert_eq!(play(processor, &[]), 0.25);
}

#[test]
fn state_texts_and_own_changes_cross_the_socket() {
    let mut config = config();
    config.state.blob = StateBlob(vec![3; 100_000]);
    let mut instance = create(&config);
    let controller = instance.controller.as_mut();
    assert_eq!(controller.params().len(), 4);
    assert_eq!(controller.save_blob(), Some(config.state.blob.clone()));
    assert_eq!(controller.format_value(GAIN, 1.5), "about 1.5");
    controller.host_param_changed(STATE, 42.0);
    assert_eq!(controller.save_blob(), Some(StateBlob(vec![42])));
    let mut changes = Vec::new();
    until("own change", || {
        controller.idle();
        controller.drain_param_changes(&mut changes);
        !changes.is_empty()
    });
    assert_eq!((changes[0].id, changes[0].value), (GAIN, 0.5));
}

/// The only test that sets the piano keys and the listener, which the whole
/// process shares.
#[test]
fn piano_keys_typed_in_an_editor_cross_the_socket() {
    let (typed, keys) = std::sync::mpsc::channel();
    listen_to_typing(move |key| typed.send(key).unwrap());
    let next = || keys.recv_timeout(SOON).expect("a key in time");
    set_piano_keys("zx");
    let mut instance = create(&config());
    let controller = instance.controller.as_mut();
    let key = |character: char| f64::from(character as u32);
    controller.open_editor("Test").unwrap();
    until("focus", || {
        controller.idle();
        controller.editor_focused()
    });
    // The plugin keeps the first one: P plays nothing.
    controller.host_param_changed(KEY, key('p'));
    controller.host_param_changed(KEY, key('z'));
    assert_eq!(next(), TypedKey::Down('z'));
    controller.host_param_changed(KEY, -key('z'));
    assert_eq!(next(), TypedKey::Up('z'));
    controller.host_param_changed(KEY, key('x'));
    assert_eq!(next(), TypedKey::Down('x'));
    controller.host_param_changed(KEY, 0.0);
    assert_eq!(next(), TypedKey::ReleaseAll, "the window lost the keyboard");
    // Typing off ends held notes and leaves the plugin all keys.
    controller.host_param_changed(KEY, key('x'));
    assert_eq!(next(), TypedKey::Down('x'));
    set_piano_keys("");
    controller.idle();
    assert_eq!(next(), TypedKey::ReleaseAll);
    controller.host_param_changed(KEY, key('z'));
    set_piano_keys("zx");
    controller.idle();
    controller.host_param_changed(KEY, key('x'));
    assert_eq!(next(), TypedKey::Down('x'), "no Z in between");
    // A crash with a key held ends its note.
    play(instance.processor.as_mut(), &[set(COMMAND, COMMAND_CRASH)]);
    assert_eq!(next(), TypedKey::ReleaseAll);
    instance.controller.idle();
    assert!(!instance.controller.editor_focused());
    set_piano_keys("");
}

#[test]
fn a_crash_plays_silence_and_keeps_the_last_state() {
    for command in [COMMAND_CRASH, COMMAND_PANIC] {
        let mut instance = create(&config());
        assert_eq!(play(instance.processor.as_mut(), &[]), 0.25);
        instance.controller.host_param_changed(STATE, 7.0);
        assert_eq!(instance.controller.save_blob(), Some(StateBlob(vec![7])));
        let silent = play(instance.processor.as_mut(), &[set(COMMAND, command)]);
        assert_eq!(silent, 0.0);
        until("crash", || crashed(&instance));
        assert_eq!(play(instance.processor.as_mut(), &[]), 0.0);
        until("signal name", || {
            matches!(
                instance.controller.sandbox(),
                SandboxStatus::Crashed { reason } if reason.contains("signal")
            )
        });
        assert_eq!(instance.controller.save_blob(), Some(StateBlob(vec![7])));
        let text = instance.controller.format_value(GAIN, 1.0);
        assert_eq!(text, "1", "the descriptor's own text");
    }
}

#[test]
fn a_changed_state_arrives_without_a_save() {
    let mut instance = create(&config());
    instance.controller.host_param_changed(STATE, 9.0);
    // Long enough for the helper to send it on its own.
    std::thread::sleep(Duration::from_secs(4));
    play(instance.processor.as_mut(), &[set(COMMAND, COMMAND_CRASH)]);
    until("crash", || crashed(&instance));
    assert_eq!(instance.controller.save_blob(), Some(StateBlob(vec![9])));
}

#[test]
fn a_hang_never_holds_the_audio_thread_and_ends_as_a_crash() {
    let mut instance = registry(false).instantiate(&config(), &SETUP).unwrap();
    let processor = instance.processor.as_mut();
    assert_eq!(play(processor, &[set(COMMAND, COMMAND_HANG)]), 0.0);
    let started = Instant::now();
    for _ in 0..1000 {
        assert_eq!(play(processor, &[]), 0.0);
    }
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "only the first late block waits"
    );
    until("end of the hang", || {
        instance.controller.idle();
        crashed(&instance)
    });
}

#[test]
fn a_late_block_is_silent_at_the_deadline_and_the_plugin_comes_back() {
    let mut instance = registry(false).instantiate(&config(), &SETUP).unwrap();
    let processor = instance.processor.as_mut();
    let started = Instant::now();
    processor.set_deadline(started + Duration::from_millis(5));
    assert_eq!(play(processor, &[set(COMMAND, COMMAND_SLOW)]), 0.0);
    assert!(processor.missed_deadline());
    assert!(started.elapsed() < SLOW_BLOCK / 2, "gave up in time");
    until("next good block", || {
        processor.set_deadline(Instant::now() + SLOW_BLOCK);
        play(processor, &[]) == 0.25
    });
    assert!(!processor.missed_deadline());
    assert_eq!(instance.controller.sandbox(), SandboxStatus::Running);
}

#[test]
fn a_plugin_that_crashes_while_loading_is_an_error() {
    let mut config = config();
    config.state.blob = StateBlob(CRASHING_STATE.to_vec());
    let error = registry(false).instantiate(&config, &SETUP).err().unwrap();
    assert!(
        matches!(&error, PluginError::CreateFailed { reason, .. } if reason.contains("signal")),
        "{error}"
    );
}

#[test]
fn a_missing_helper_is_an_error() {
    let sandbox = Sandbox {
        helper: "/nonexistent/helper".into(),
        by_default: true,
    };
    let catalog = PluginCatalog {
        entries: vec![CatalogEntry {
            format: PluginFormat::Clap,
            path: PathBuf::new(),
            modified: 0,
            result: Ok(vec![descriptor()]),
        }],
    };
    let registry = registry_with_plugins(&catalog, Some(&sandbox));
    let created = registry.instantiate(&ProcessorConfig::new(descriptor().processor_id()), &SETUP);
    assert!(matches!(created, Err(PluginError::CreateFailed { .. })));
}

/// The processor a `sync` installed.
fn installed(commands: Vec<EngineCommand>) -> Option<Box<dyn Processor>> {
    commands.into_iter().find_map(|command| match command {
        EngineCommand::InstallProcessor { mut processor, .. } => {
            processor.0.set_offline();
            Some(processor.0)
        }
        _ => None,
    })
}

#[test]
fn reload_restores_a_crashed_plugin_and_the_project_survives() {
    let mut project = Project::new_default();
    let id = project.allocate_effect_slot_id();
    let mut saved = config();
    saved.state.set_param(GAIN, Some(2.0));
    project.mixer.tracks[1]
        .effects
        .push(EffectSlot::new(id, saved));
    let key = ProcessorKey::Effect(id);
    let mut host = ProcessorHost::new(Arc::new(registry(false)), SETUP);
    let mut processor = installed(host.sync(&project)).unwrap();
    assert_eq!(play(processor.as_mut(), &[]), 0.5);
    host.controller_mut(key)
        .unwrap()
        .host_param_changed(STATE, 5.0);
    host.capture_blobs(&mut project);
    let before = project.clone();

    play(processor.as_mut(), &[set(COMMAND, COMMAND_CRASH)]);
    until("crash", || host.crashed(key).is_some());
    assert_eq!(host.crashes().count(), 1);
    host.capture_blobs(&mut project);
    assert_eq!(project, before, "a crash costs no saved state");
    assert!(installed(host.sync(&project)).is_none(), "stays crashed");

    assert!(host.reload(key));
    let mut processor = installed(host.sync(&project)).unwrap();
    assert_eq!(host.crashed(key), None);
    assert_eq!(play(processor.as_mut(), &[]), 0.5, "parameters are back");
    let blob = host.controller_mut(key).unwrap().save_blob();
    assert_eq!(blob, Some(StateBlob(vec![5])), "so is the state");
}

#[test]
fn the_default_applies_to_plugins_without_a_setting() {
    let plugin = |sandbox| ProcessorConfig {
        sandbox,
        ..config()
    };
    assert!(registry(true).sandboxes(&plugin(None)));
    assert!(!registry(true).sandboxes(&plugin(Some(false))));
    assert!(!registry(false).sandboxes(&plugin(None)));
    assert!(registry(false).sandboxes(&plugin(Some(true))));
    let builtin = ProcessorConfig {
        sandbox: Some(true),
        ..ProcessorConfig::new(studio_plugin::ProcessorId::new("openstudio.delay"))
    };
    assert!(!registry(true).sandboxes(&builtin), "built-ins stay in");
}
