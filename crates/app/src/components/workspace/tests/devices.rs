//! Audio and MIDI devices that come and go under the running window.

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use studio_core::{
    AutomationTarget, ControllerLink, Edit, EffectSlot, LinkTarget, MixerAutomation,
    MixerTrackField, MixerTrackIndex, MonitorMode, Tick,
};
use studio_engine::fake::FakeBackend;
use studio_engine::monitor::monitor_ring;
use studio_engine::{AudioEngine, EngineConfig, StreamEvent};
use studio_plugin::{
    ParamId, ProcessBlock, ProcessSetup, Processor, ProcessorConfig, ProcessorFactory, ProcessorId,
    ProcessorInfo, ProcessorInstance, ProcessorKind, ProcessorState, Registry,
};
use studio_project::AudioSettings;

use super::super::config::{DEVICE_POLL_INTERVAL, MAX_AUTO_RESTARTS};
use super::*;
use crate::audio::midi::{Backend, OnMessage, Port, SendMessage};
use crate::audio::monitor::{MonitorOpener, MonitorStream};

const RATE: u32 = 48_000;
const BLOCK: usize = 512;
const INTERFACE: &str = "Interface";
const SPEAKERS: &str = "Speakers";

struct Rig<'a> {
    backend: FakeBackend,
    midi: Rc<FakeMidi>,
    /// Lost flags of the monitor streams opened so far.
    monitors: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
    workspace: Entity<Workspace>,
    cx: &'a mut VisualTestContext,
}

/// The window on fake devices, set to play on `device`.
fn rig<'a>(cx: &'a mut TestAppContext, backend: &FakeBackend, device: Option<&str>) -> Rig<'a> {
    let settings = AudioSettings {
        device_name: device.map(str::to_owned),
        sample_rate: RATE,
        ..AudioSettings::default()
    };
    let config = EngineConfig {
        preferred_sample_rate: RATE,
        buffer_frames: settings.buffer_frames,
        device_name: settings.device_name.clone(),
        follow_device_rate: false,
    };
    let opened = AudioEngine::start_or_fall_back(backend, &config);
    let monitors: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
    let streams = monitors.clone();
    let opener: MonitorOpener = Arc::new(move |_| {
        let lost = Arc::new(AtomicBool::new(false));
        streams.lock().unwrap().push(lost.clone());
        let (feeder, ring) = monitor_ring(2, BLOCK);
        Ok((MonitorStream::new(Box::new(feeder), lost), ring))
    });
    let midi = Rc::new(FakeMidi::default());
    let shared = Arc::new(backend.clone());
    let (workspace, cx) = launch_on(cx, midi.clone(), |cx| {
        crate::audio::init_with(&settings, opened, shared, opener, cx);
    });
    let mut rig = Rig {
        backend: backend.clone(),
        midi,
        monitors,
        workspace,
        cx,
    };
    rig.run();
    rig
}

impl Rig<'_> {
    /// Lets the bridge poll and tasks finish, with the device asking for
    /// audio in between.
    fn run(&mut self) {
        for _ in 0..4 {
            self.backend.pump(BLOCK);
            self.cx.executor().advance_clock(Duration::from_millis(60));
            self.cx.run_until_parked();
        }
    }

    /// Lets the device watch look for devices once.
    fn poll(&mut self) {
        self.cx.executor().advance_clock(DEVICE_POLL_INTERVAL);
        self.cx.run_until_parked();
        self.run();
    }

    fn play_at(&mut self, position: Tick) {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                this.send(EngineCommand::SetPosition(position), cx);
                this.send(EngineCommand::Play, cx);
            });
        });
        self.run();
        assert!(self.state().playing);
    }

    fn state(&mut self) -> EngineState {
        self.cx
            .update(|_, cx| AppState::global(cx).engine.read(cx).state().clone())
    }

    fn health(&mut self) -> studio_state::EngineHealth {
        self.cx
            .update(|_, cx| AppState::global(cx).engine.read(cx).health())
    }

    fn apply(&mut self, edit: Edit) {
        self.cx.update(|_, cx| {
            let project = AppState::global(cx).project.clone();
            project.update(cx, |project, cx| project.apply(edit, cx).unwrap());
        });
        self.run();
    }

    fn notices(&mut self) -> usize {
        self.cx.update(|window, cx| window.notifications(cx).len())
    }
}

#[gpui::test]
fn an_unplugged_device_falls_back_and_playback_returns_with_it(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE), (INTERFACE, RATE)]);
    let mut rig = rig(cx, &backend, Some(INTERFACE));
    assert_eq!(backend.playing_on(), [INTERFACE]);
    rig.play_at(Tick(96));

    backend.unplug(INTERFACE);
    rig.run();
    assert_eq!(backend.playing_on(), [SPEAKERS]);
    let state = rig.state();
    assert!(state.playing, "playback goes on");
    assert!(state.playhead >= Tick(96), "from where it was: {state:?}");
    let health = rig.health();
    assert_eq!(health.device.as_deref(), Some(SPEAKERS));
    assert_eq!(health.missing_device.as_deref(), Some(INTERFACE));

    // Nothing changes until the device is back.
    rig.poll();
    assert_eq!(backend.opened().len(), 2);
    backend.plug(INTERFACE, RATE, 2);
    rig.poll();
    assert_eq!(backend.playing_on(), [INTERFACE]);
    assert!(rig.state().playing);
    let health = rig.health();
    assert_eq!(health.device.as_deref(), Some(INTERFACE));
    assert_eq!(health.missing_device, None);
}

#[gpui::test]
fn losing_the_only_device_pauses_until_one_appears(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    rig.play_at(Tick(96));
    let before = rig.state().playhead;

    backend.unplug(SPEAKERS);
    rig.run();
    rig.poll();
    assert!(backend.playing_on().is_empty());
    let state = rig.state();
    assert!(!state.playing);
    assert!(state.playhead >= before);
    assert!(!rig.health().attached);
    assert!(rig.notices() > 0);
    // The app stays usable without audio.
    rig.apply(Edit::SetTempo {
        tempo: studio_core::Bpm(90.0),
    });

    backend.plug("Headphones", RATE, 2);
    rig.poll();
    assert_eq!(backend.playing_on(), ["Headphones"]);
    let resumed = rig.state();
    assert!(!resumed.playing, "it must not start by itself");
    assert_eq!(resumed.playhead, state.playhead);
    assert_eq!(resumed.tempo, studio_core::Bpm(90.0));
}

#[gpui::test]
fn starting_without_the_chosen_device_uses_the_default(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, Some(INTERFACE));
    assert_eq!(rig.health().missing_device.as_deref(), Some(INTERFACE));
    assert_eq!(rig.notices(), 1);
}

#[gpui::test]
fn starting_without_any_device_waits_for_one(cx: &mut TestAppContext) {
    let backend = FakeBackend::default();
    let mut rig = rig(cx, &backend, None);
    assert!(!rig.health().attached);
    backend.plug(SPEAKERS, RATE, 2);
    rig.poll();
    assert!(rig.health().attached);
    rig.play_at(Tick(0));
}

/// Remembers the rate it was last prepared for and can be told to panic.
#[derive(Default)]
struct Probe {
    prepared: AtomicUsize,
    rate: AtomicUsize,
    panics: AtomicBool,
}

struct ProbeEffect(Arc<Probe>);

impl Processor for ProbeEffect {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.0.prepared.fetch_add(1, Ordering::Relaxed);
        self.0
            .rate
            .store(setup.sample_rate as usize, Ordering::Relaxed);
    }
    fn reset(&mut self) {}
    fn set_param(&mut self, _: ParamId, _: f64) {}
    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        assert!(!self.0.panics.load(Ordering::Relaxed), "probe exploded");
        for (output, input) in block.outputs.iter_mut().zip(block.inputs) {
            output.copy_from_slice(input);
        }
    }
}

struct ProbeFactory(ProcessorInfo, Arc<Probe>);

impl ProcessorFactory for ProbeFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }
    fn create(&self, _: &ProcessorState) -> Result<ProcessorInstance, studio_plugin::PluginError> {
        Ok(ProcessorInstance {
            controller: Box::new(studio_plugin::ParamController::new(Vec::new())),
            processor: Box::new(ProbeEffect(self.1.clone())),
        })
    }
}

/// Puts a probe effect on the master.
fn add_probe(rig: &mut Rig<'_>) -> Arc<Probe> {
    let probe = Arc::new(Probe::default());
    let id = ProcessorId::new("test.probe");
    let info = ProcessorInfo {
        id: id.clone(),
        name: "Probe".into(),
        vendor: "Test".into(),
        kind: ProcessorKind::Effect,
    };
    let mut registry = Registry::with_builtins();
    registry
        .register(Arc::new(ProbeFactory(info, probe.clone())))
        .unwrap();
    rig.cx.update(|_, cx| {
        let bridge = AppState::global(cx).engine.clone();
        bridge.update(cx, |bridge, cx| bridge.set_registry(Arc::new(registry), cx));
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| {
            let slot = EffectSlot::new(project.allocate_effect_slot_id(), ProcessorConfig::new(id));
            project
                .apply(
                    Edit::AddEffect {
                        track: MixerTrackIndex(0),
                        slot,
                        index: 0,
                    },
                    cx,
                )
                .unwrap();
        });
    });
    rig.run();
    assert_eq!(probe.prepared.load(Ordering::Relaxed), 1);
    probe
}

#[gpui::test]
fn a_rate_change_reopens_at_the_new_rate_and_prepares_plugins_again(cx: &mut TestAppContext) {
    const NEW_RATE: u32 = 44_100;
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    let probe = add_probe(&mut rig);
    rig.play_at(Tick(96));

    backend.set_rate(SPEAKERS, NEW_RATE);
    rig.run();
    // The device's rate wins over the one in the settings.
    assert_eq!(backend.opened().last().unwrap().sample_rate, NEW_RATE);
    assert_eq!(rig.health().sample_rate, NEW_RATE);
    assert_eq!(probe.rate.load(Ordering::Relaxed), NEW_RATE as usize);
    assert!(rig.state().playing);
    assert!(rig.state().playhead >= Tick(96));
}

#[gpui::test]
fn a_new_buffer_size_restarts_the_stream_and_keeps_the_place(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    rig.play_at(Tick(96));
    let workspace = rig.workspace.clone();
    rig.cx.update(|window, cx| {
        let settings = AudioSettings {
            buffer_frames: 64,
            ..crate::audio::settings(cx)
        };
        crate::audio::set_settings(settings, cx);
        workspace.update(cx, |this, cx| this.restart_audio(window, cx));
    });
    rig.run();
    assert_eq!(backend.opened().last().unwrap().buffer_frames, 64);
    assert_eq!(backend.playing_on(), [SPEAKERS]);
    assert!(rig.state().playing);
    assert!(rig.state().playhead >= Tick(96));
}

#[gpui::test]
fn a_crashing_effect_leaves_the_app_running_and_paused(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    let probe = add_probe(&mut rig);
    rig.play_at(Tick(96));

    probe.panics.store(true, Ordering::Relaxed);
    backend.pump(BLOCK);
    probe.panics.store(false, Ordering::Relaxed);
    rig.run();
    assert_eq!(backend.opened().len(), 2, "restarted");
    assert!(!rig.state().playing);
    assert!(rig.state().playhead >= Tick(96));
    assert!(rig.notices() > 0);

    // One that crashes every time is given up on, not restarted forever.
    probe.panics.store(true, Ordering::Relaxed);
    for _ in 0..MAX_AUTO_RESTARTS + 3 {
        rig.poll();
    }
    assert_eq!(backend.opened().len(), 1 + MAX_AUTO_RESTARTS);
    assert!(!rig.health().attached);

    // Restarting by hand works once the cause is gone.
    probe.panics.store(false, Ordering::Relaxed);
    let workspace = rig.workspace.clone();
    rig.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| this.restart_audio(window, cx));
    });
    rig.run();
    assert!(rig.health().attached);
}

#[gpui::test]
fn underruns_add_up_over_restarts(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    // Slow test machines may add underruns of their own.
    for _ in 0..500 {
        backend.report(SPEAKERS, StreamEvent::Xrun);
    }
    rig.run();
    assert!(rig.health().xruns >= 500);
    backend.set_rate(SPEAKERS, 44_100);
    rig.run();
    for _ in 0..500 {
        backend.report(SPEAKERS, StreamEvent::Xrun);
    }
    rig.run();
    assert!(rig.health().xruns >= 1_000);
}

#[gpui::test]
fn a_rerouted_stream_shows_its_new_device(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    let streams = backend.opened().len();
    backend.plug("Headphones", RATE, 2);
    backend.make_default("Headphones");
    backend.report(SPEAKERS, StreamEvent::Rerouted);
    rig.run();
    assert_eq!(backend.opened().len(), streams, "it keeps running");
    assert_eq!(rig.health().device.as_deref(), Some("Headphones"));
}

#[gpui::test]
fn monitoring_opens_its_input_again_after_a_loss_or_restart(cx: &mut TestAppContext) {
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    for field in [
        MixerTrackField::Input(Some(0)),
        MixerTrackField::Monitor(MonitorMode::On),
    ] {
        rig.apply(Edit::SetMixerTrack {
            index: MixerTrackIndex(1),
            field,
        });
    }
    let opened = |rig: &Rig<'_>| rig.monitors.lock().unwrap().len();
    assert_eq!(opened(&rig), 1);

    rig.monitors.lock().unwrap()[0].store(true, Ordering::Release);
    rig.poll();
    assert_eq!(opened(&rig), 2);
    rig.poll();
    assert_eq!(opened(&rig), 2, "the new stream is fine");

    // A new engine cannot hear the old engine's input.
    backend.set_rate(SPEAKERS, 44_100);
    rig.run();
    assert_eq!(opened(&rig), 3);
}

/// The port and bytes of each message.
type SentMessages = Rc<RefCell<Vec<(String, Vec<u8>)>>>;

/// MIDI ports a test plugs and unplugs.
#[derive(Default)]
struct FakeMidi {
    ports: RefCell<Vec<Port>>,
    open: Rc<RefCell<HashMap<String, OnMessage>>>,
    /// Messages sent to outputs, with the port name.
    sent: SentMessages,
}

struct FakeConnection(String, Rc<RefCell<HashMap<String, OnMessage>>>);

impl Drop for FakeConnection {
    fn drop(&mut self) {
        self.1.borrow_mut().remove(&self.0);
    }
}

impl FakeMidi {
    fn plug(&self, id: &str, name: &str) {
        self.ports.borrow_mut().push(Port {
            id: id.into(),
            name: name.into(),
        });
    }

    fn unplug(&self, id: &str) {
        self.ports.borrow_mut().retain(|port| port.id != id);
    }

    /// Whether the app listens to the port.
    fn play(&self, id: &str, message: &[u8]) -> bool {
        self.open
            .borrow_mut()
            .get_mut(id)
            .map(|on_message| on_message(message))
            .is_some()
    }
}

impl Backend for FakeMidi {
    fn inputs(&self) -> Option<Vec<Port>> {
        Some(self.ports.borrow().clone())
    }

    fn connect_input(&self, id: &str, on_message: OnMessage) -> Option<Box<dyn Any>> {
        self.open.borrow_mut().insert(id.to_owned(), on_message);
        Some(Box::new(FakeConnection(id.to_owned(), self.open.clone())))
    }

    fn connect_output(&self, name: &str) -> Option<SendMessage> {
        let (name, sent) = (name.to_owned(), self.sent.clone());
        Some(Box::new(move |message| {
            sent.borrow_mut().push((name.clone(), message.to_vec()));
            true
        }))
    }
}

/// Longer than the time between looks for MIDI ports.
const MIDI_RESCAN: Duration = Duration::from_millis(1_100);

#[gpui::test]
fn a_replugged_controller_keeps_its_links(cx: &mut TestAppContext) {
    const CC: u8 = 20;
    let backend = FakeBackend::new(&[(SPEAKERS, RATE)]);
    let mut rig = rig(cx, &backend, None);
    let rescan = |rig: &mut Rig<'_>| {
        rig.cx.executor().advance_clock(MIDI_RESCAN);
        rig.run();
    };
    rig.apply(Edit::SetControllerLinks {
        links: vec![ControllerLink {
            cc: CC,
            target: LinkTarget::Value(AutomationTarget::MixerTrack {
                track: MixerTrackIndex(1),
                param: MixerAutomation::Volume,
            }),
            ..ControllerLink::default()
        }],
    });
    let volume = |rig: &mut Rig<'_>| {
        rig.cx
            .update(|_, cx| AppState::global(cx).project.read(cx).project().mixer.tracks[1].volume)
    };

    rig.midi.plug("1", "Knobs");
    rescan(&mut rig);
    assert!(rig.midi.play("1", &[0xb0, CC, 0]));
    rescan(&mut rig);
    assert_eq!(volume(&mut rig), 0.0);

    // Unplugged while a key and the wheel are held: neither gets stuck.
    assert!(rig.midi.play("1", &[0x90, 60, 100]));
    assert!(rig.midi.play("1", &[0xe0, 0, 0x7f]));
    rig.run();
    rig.midi.unplug("1");
    rescan(&mut rig);
    assert!(!rig.midi.play("1", &[0xb0, CC, 127]));
    let idle = rig.workspace.clone();
    assert!(rig.cx.update(|_, cx| idle.read(cx).live.is_idle()));

    rig.midi.plug("1", "Knobs");
    rescan(&mut rig);
    assert!(rig.midi.play("1", &[0xb0, CC, 127]));
    rescan(&mut rig);
    assert!(volume(&mut rig) > 0.9);
}

#[test]
fn a_chosen_controller_is_found_again_under_a_new_port_id() {
    use crate::audio::midi::Inputs;

    let midi = Rc::new(FakeMidi::default());
    let (mut inputs, _queue) = Inputs::new(midi.clone(), Some(vec!["20:0".into()]));
    midi.plug("20:0", "Keys");
    midi.plug("24:0", "Pads");
    assert!(inputs.refresh().is_empty());
    assert!(midi.play("20:0", &[0x90, 60, 100]));
    assert!(!midi.play("24:0", &[0x90, 60, 100]), "not chosen");

    midi.unplug("20:0");
    assert_eq!(inputs.refresh().len(), 1);
    // ALSA numbers clients as they come.
    midi.plug("28:0", "Keys");
    inputs.refresh();
    assert!(midi.play("28:0", &[0x90, 60, 100]));
    assert!(!midi.play("24:0", &[0x90, 60, 100]));
}
