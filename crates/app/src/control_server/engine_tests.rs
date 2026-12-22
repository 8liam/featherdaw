#![allow(clippy::panic, reason = "test")]

//! Drives the handler against a real renderer, with no audio device: what
//! is built over the socket must sound without reopening the project.

use std::path::{Path, PathBuf};

use gpui::TestAppContext;
use serde_json::json;
use studio_control::{AudioProbes, RequestPayload, Response};
use studio_engine::Renderer;
use studio_state::AppState;

use super::handler::handle;
use super::types::Handled;

const RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 512;
/// Stereo frames rendered after play: a tenth of a second, well inside
/// the note.
const RENDER_FRAMES: usize = 4_800;
/// Master peak in dBFS the regression test expects at least.
const AUDIBLE_DB: f32 = -40.0;
/// Frames for a fader change to take effect and then be measured.
const SETTLE_FRAMES: usize = 2_048;
/// Master peak in dBFS below which the master counts as silent.
const SILENT_DB: f32 = -100.0;

/// A loud mono square wave.
fn write_tone(dir: &Path) -> PathBuf {
    let path = dir.join("tone.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..RATE {
        let sign = if (frame / 50) % 2 == 0 { 1 } else { -1 };
        writer.write_sample(sign * 20_000_i16).unwrap();
    }
    writer.finalize().unwrap();
    path
}

/// App stores wired to a renderer the test pulls audio from.
fn init(cx: &mut TestAppContext) -> Renderer {
    let (renderer, handle) = Renderer::new(RATE, BLOCK_FRAMES);
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init(cx, Some(Box::new(handle)));
        AppState::global(cx)
            .engine
            .clone()
            .update(cx, |bridge, _| bridge.set_sample_rate(RATE));
    });
    renderer
}

fn send(payload: serde_json::Value, cx: &mut TestAppContext) -> Response {
    let payload: RequestPayload = serde_json::from_value(payload).unwrap();
    match cx.update(|cx| handle(payload, &AudioProbes::new(), cx)) {
        Handled::Ready(Ok(response)) => response,
        Handled::Ready(Err(error)) => panic!("request failed: {error:?}"),
        Handled::Later(_) => panic!("only immediate requests are sent here"),
    }
}

fn command(command: serde_json::Value, cx: &mut TestAppContext) -> Response {
    send(json!({ "command": command }), cx)
}

fn live(command: serde_json::Value, cx: &mut TestAppContext) -> Response {
    send(json!({ "live": command }), cx)
}

/// Loudest sample of `frames` stereo frames, in dBFS.
fn render_peak_db(renderer: &mut Renderer, frames: usize) -> f32 {
    let mut block = vec![0.0_f32; BLOCK_FRAMES * 2];
    let mut peak = 0.0_f32;
    for _ in 0..frames.div_ceil(BLOCK_FRAMES) {
        renderer.render(&mut block);
        peak = block
            .iter()
            .fold(peak, |peak, sample| peak.max(sample.abs()));
    }
    20.0 * peak.max(f32::MIN_POSITIVE).log10()
}

#[gpui::test]
fn a_song_built_over_the_socket_sounds_without_reopening(cx: &mut TestAppContext) {
    let mut renderer = init(cx);
    let dir = tempfile::tempdir().unwrap();
    let tone = write_tone(dir.path());

    let Response::ChannelAdded { channel, .. } = command(
        json!({ "op": "add_sampler_channel", "sample": tone, "name": "Tone" }),
        cx,
    ) else {
        panic!("no channel added");
    };
    let Response::PatternCreated { pattern } =
        command(json!({ "op": "create_pattern", "name": "Hit" }), cx)
    else {
        panic!("no pattern created");
    };
    command(
        json!({ "op": "write_notes", "pattern": pattern, "channel": channel,
                "notes": [{ "start": 0, "length": 96, "key": 60, "velocity": 1.0 }] }),
        cx,
    );
    let track = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .tracks[0]
            .id
    });
    command(
        json!({ "op": "place_pattern_clips",
                "clips": [{ "track": track, "pattern": pattern, "start": 0 }] }),
        cx,
    );
    // The sample decodes in the background.
    cx.run_until_parked();

    live(json!({ "op": "set_play_mode", "mode": "song" }), cx);
    live(json!({ "op": "play" }), cx);
    let peak = render_peak_db(&mut renderer, RENDER_FRAMES);
    assert!(peak > AUDIBLE_DB, "master silent after play: {peak} dBFS");

    // The engine reports what it rendered.
    let Response::Ui(ui) = live(json!({ "op": "describe_ui" }), cx) else {
        panic!("no ui view");
    };
    let health = ui.engine.unwrap();
    assert!(health.running, "{health:?}");
    assert_eq!(health.sample_rate, RATE);
    assert!(health.master_peak_db > AUDIBLE_DB, "{health:?}");
    let Response::Status(status) = send(json!("status"), cx) else {
        panic!("no status");
    };
    assert!(status.engine.unwrap().running);

    // A mixer edit made after the song started reaches the audio too.
    command(
        json!({ "op": "set_mixer_track", "track": 0,
                "setting": { "setting": "volume", "value": 0.0 } }),
        cx,
    );
    let bridge = cx.update(|cx| AppState::global(cx).engine.clone());
    bridge.update(cx, |bridge, cx| bridge.tick(cx));
    render_peak_db(&mut renderer, SETTLE_FRAMES);
    let peak = render_peak_db(&mut renderer, SETTLE_FRAMES);
    assert!(peak < SILENT_DB, "master still plays at {peak} dBFS");
}

#[gpui::test]
fn health_reports_an_engine_that_never_rendered(cx: &mut TestAppContext) {
    let _renderer = init(cx);
    let Response::Status(status) = send(json!("status"), cx) else {
        panic!("no status");
    };
    let health = status.engine.unwrap();
    assert!(!health.running, "{health:?}");
    assert_eq!(health.last_callback_ms, None);
    assert_eq!(health.master_peak_db, studio_plugin::visual::SILENCE_DB);
}

/// A hosted plugin whose first sandboxed instance has crashed.
mod crashing {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use studio_plugin::{
        Controller, ParamDescriptor, PluginError, ProcessBlock, ProcessSetup, Processor,
        ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorKind,
        ProcessorState, SandboxStatus,
    };

    pub(super) const ID: &str = "clap:test.crashing";
    pub(super) const REASON: &str = "killed by signal 11";

    pub(super) struct Factory {
        info: ProcessorInfo,
        crashed_before: AtomicBool,
    }

    impl Factory {
        pub(super) fn shared() -> Arc<dyn ProcessorFactory> {
            Arc::new(Self {
                info: ProcessorInfo {
                    id: ProcessorId::new(ID),
                    name: "Crashing".into(),
                    vendor: String::new(),
                    kind: ProcessorKind::Effect,
                },
                crashed_before: AtomicBool::new(false),
            })
        }
    }

    fn instance(status: SandboxStatus) -> ProcessorInstance {
        ProcessorInstance {
            processor: Box::new(Silent),
            controller: Box::new(Status(status)),
        }
    }

    impl ProcessorFactory for Factory {
        fn info(&self) -> &ProcessorInfo {
            &self.info
        }

        fn create(&self, _: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
            Ok(instance(SandboxStatus::Off))
        }

        fn can_sandbox(&self) -> bool {
            true
        }

        fn create_sandboxed(
            &self,
            _: &ProcessorState,
            _: &ProcessSetup,
        ) -> Result<ProcessorInstance, PluginError> {
            Ok(instance(
                if self.crashed_before.swap(true, Ordering::Relaxed) {
                    SandboxStatus::Running
                } else {
                    SandboxStatus::Crashed {
                        reason: REASON.into(),
                    }
                },
            ))
        }
    }

    struct Silent;

    impl Processor for Silent {
        fn prepare(&mut self, _: &ProcessSetup) {}
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut ProcessBlock<'_>) {}
        fn set_param(&mut self, _: studio_plugin::ParamId, _: f64) {}
    }

    struct Status(SandboxStatus);

    impl Controller for Status {
        fn params(&self) -> &[ParamDescriptor] {
            &[]
        }

        fn sandbox(&self) -> SandboxStatus {
            self.0.clone()
        }
    }
}

#[gpui::test]
fn a_crashed_plugin_is_reported_and_reloads(cx: &mut TestAppContext) {
    let _renderer = init(cx);
    let events = std::rc::Rc::new(std::cell::Cell::new(0));
    cx.update(|cx| {
        let engine = AppState::global(cx).engine.clone();
        let seen = std::rc::Rc::clone(&events);
        cx.subscribe(&engine, move |_, event, _| {
            if matches!(event, studio_state::EngineEvent::CrashesChanged) {
                seen.set(seen.get() + 1);
            }
        })
        .detach();
        engine.update(cx, |bridge, cx| {
            let mut registry = (**bridge.processors().registry()).clone();
            assert!(registry.register(crashing::Factory::shared()).is_ok());
            bridge.set_registry(std::sync::Arc::new(registry), cx);
        });
    });
    let ui = |cx: &mut TestAppContext| {
        let Response::Ui(ui) = live(json!({ "op": "describe_ui" }), cx) else {
            panic!("expected a ui view");
        };
        ui.plugins
    };
    let look = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let engine = AppState::global(cx).engine.clone();
            engine.update(cx, |bridge, cx| {
                bridge.tick(cx);
                bridge.check_crashes(cx)
            })
        })
    };

    let added = command(
        json!({ "op": "add_effect", "track": 1, "processor": crashing::ID }),
        cx,
    );
    let Response::EffectAdded { slot, .. } = added else {
        panic!("no effect added: {added:?}");
    };
    assert!(!look(cx));
    assert!(ui(cx).crashed.is_empty());

    let owner = json!({ "owner": "effect", "slot": slot });
    command(
        json!({ "op": "set_plugin_sandbox", "owner": owner, "sandbox": true }),
        cx,
    );
    assert!(look(cx));
    assert!(!look(cx), "a crash is news once");
    let crashed = ui(cx).crashed;
    assert_eq!(crashed.len(), 1);
    assert_eq!(crashed[0].reason, crashing::REASON);
    assert_eq!(events.get(), 1);

    live(json!({ "op": "reload_plugin", "owner": owner }), cx);
    look(cx);
    assert!(ui(cx).crashed.is_empty());
    assert_eq!(events.get(), 2);

    live(json!({ "op": "set_sandbox_default", "on": true }), cx);
    assert!(ui(cx).sandbox_default);
    assert!(studio_project::load_settings().is_ok_and(|settings| settings.sandbox_plugins));
}
