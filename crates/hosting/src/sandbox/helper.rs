//! The helper process: `featherdaw --sandbox-plugin` hosts one plugin.
//!
//! The main thread owns the plugin's controller and editor and answers the
//! control socket. An audio thread renders blocks from the shared ring.

use std::ffi::OsString;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use studio_host_common::{PluginDescriptor, TypedKey};
use studio_plugin::{
    Controller, PluginError, ProcessSetup, Processor, ProcessorFactory, ProcessorInstance,
    ProcessorState, StateBlob,
};

use super::config::{
    EDITOR_INTERVAL, EXIT_POLL, EXIT_TIMEOUT, HELPER_FAILED, IDLE_INTERVAL, MIN_PERIOD,
    RING_EVENTS, SANDBOX_FLAG, STATE_INTERVAL,
};
use super::shared::Shared;
use super::sys;
use super::wire::{Create, CreateError, Created, FromHelper, Reply, ToHelper, receive, send};

/// Finds the factory of a plugin.
pub type ResolvePlugin = fn(&PluginDescriptor) -> Option<Arc<dyn ProcessorFactory>>;

/// When the arguments (without the program name) are `--sandbox-plugin`,
/// hosts one plugin until the app closes the control socket and returns the
/// exit code. Returns `None` for a normal start. Call on the main thread.
/// `resolve` finds the plugin's factory; tests pass their own.
pub fn run_sandbox_helper_with(args: &[OsString], resolve: ResolvePlugin) -> Option<ExitCode> {
    if args.first()? != SANDBOX_FLAG {
        return None;
    }
    Some(match run(resolve) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plugin sandbox: {error}");
            ExitCode::from(HELPER_FAILED)
        }
    })
}

/// The app is gone or done with the plugin. A plugin that hangs while it is
/// torn down must not keep the process alive.
fn exit_soon() {
    std::thread::sleep(EXIT_TIMEOUT);
    sys::exit_now();
}

fn run(resolve: ResolvePlugin) -> std::io::Result<()> {
    let mut control = UnixStream::from(sys::take_channel()?);
    let mut reader = control.try_clone()?;
    let ToHelper::Create(create) = receive(&mut reader)? else {
        return Err(std::io::Error::other("the first message creates nothing"));
    };
    let setup = ProcessSetup {
        sample_rate: create.sample_rate,
        max_block_frames: create.max_block_frames,
    };
    let shared = Arc::new(Shared::open(&create.memory, setup.max_block_frames)?);
    let instance = match load(*create, &setup, resolve) {
        Ok(instance) => instance,
        Err(error) => return send(&mut control, &FromHelper::Created(Err(error))),
    };
    let ProcessorInstance {
        processor,
        controller,
    } = instance;
    shared.set_latency(processor.latency());
    let created = Created {
        params: controller.params().to_vec(),
        sidechain_input: processor.sidechain_input(),
        accepts_notes: processor.accepts_notes(),
        has_editor: controller.has_editor(),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let audio = std::thread::Builder::new()
        .name("sandbox audio".into())
        .spawn({
            let stop = Arc::clone(&stop);
            move || render(processor, &shared, &stop, &setup)
        })?;
    send(&mut control, &FromHelper::Created(Ok(created)))?;

    let (sender, inbox) = channel();
    std::thread::Builder::new()
        .name("sandbox control".into())
        .spawn(move || {
            while let Ok(message) = receive(&mut reader) {
                if sender.send(message).is_err() {
                    break;
                }
            }
            drop(sender);
            exit_soon();
        })?;
    let (typed, keys) = channel();
    studio_host_common::listen_to_typing(move |key| {
        let _ = typed.send(key);
    });
    let mut host = MainThread {
        controller,
        control,
        keys,
        editor_open: false,
        editor_focused: false,
        changed: false,
        state_sent: Instant::now(),
        state: Vec::new(),
    };
    host.run(&inbox);
    stop.store(true, Ordering::Release);
    finish(audio, host.controller);
    Ok(())
}

fn load(
    create: Create,
    setup: &ProcessSetup,
    resolve: ResolvePlugin,
) -> Result<ProcessorInstance, CreateError> {
    let state = ProcessorState {
        params: create.params,
        blob: StateBlob(create.blob),
        chain: None,
    };
    resolve(&create.descriptor)
        .ok_or_else(|| CreateError::Failed("the plugin format is not supported".into()))?
        .create_prepared(&state, setup)
        .map_err(|error| match error {
            PluginError::InvalidState { reason, .. } => CreateError::State(reason),
            PluginError::CreateFailed { reason, .. } => CreateError::Failed(reason),
            error => CreateError::Failed(error.to_string()),
        })
}

/// A panic on the audio thread must end the process, or the app would wait
/// for blocks that never come.
struct ExitOnPanic;

impl Drop for ExitOnPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            std::process::abort();
        }
    }
}

/// Renders blocks until `stop`, which it sees within `LOOK_INTERVAL`.
fn render(
    mut processor: Box<dyn Processor>,
    shared: &Shared,
    stop: &AtomicBool,
    setup: &ProcessSetup,
) -> Box<dyn Processor> {
    let _guard = ExitOnPanic;
    let period_of = |frames: usize| {
        let rate = f64::from(setup.sample_rate.max(1));
        Duration::from_secs_f64(frames as f64 / rate).max(MIN_PERIOD)
    };
    // The shortest block so far: a longer period would let the system delay
    // this thread past the deadline of a short one.
    let mut period = period_of(setup.max_block_frames);
    request_realtime(period);
    let mut events = Vec::with_capacity(RING_EVENTS);
    let mut next = 1;
    while shared.wait_for_request(next, || stop.load(Ordering::Acquire)) {
        shared.render(next, &mut events, |reset, block| {
            if period_of(block.frames) < period {
                period = period_of(block.frames);
                request_realtime(period);
            }
            if reset {
                processor.reset();
            }
            processor.process(block);
            shared.set_latency(processor.latency());
        });
        next += 1;
    }
    processor
}

fn request_realtime(period: Duration) {
    sys::request_realtime(u64::try_from(period.as_nanos()).unwrap_or(u64::MAX));
}

struct MainThread {
    controller: Box<dyn Controller>,
    control: UnixStream,
    /// Piano keys from the editor window.
    keys: Receiver<TypedKey>,
    editor_open: bool,
    editor_focused: bool,
    /// The plugin may have changed since `state` was sent.
    changed: bool,
    state_sent: Instant,
    state: Vec<u8>,
}

impl MainThread {
    /// Serves the app until it closes the socket.
    fn run(&mut self, inbox: &Receiver<ToHelper>) {
        loop {
            let wait = if self.editor_open {
                // Window events must not wait behind the socket.
                studio_host_common::pump_events(EDITOR_INTERVAL);
                Duration::ZERO
            } else {
                studio_host_common::pump_events(Duration::ZERO);
                IDLE_INTERVAL
            };
            match inbox.recv_timeout(wait) {
                Ok(message) => {
                    self.handle(message);
                    while let Ok(message) = inbox.try_recv() {
                        self.handle(message);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.idle();
        }
    }

    /// A failed write means the app is gone; the reading thread notices too.
    fn send(&mut self, message: &FromHelper) {
        let _ = send(&mut self.control, message);
    }

    fn handle(&mut self, message: ToHelper) {
        let (call, reply) = match message {
            ToHelper::FormatValue { call, id, value } => {
                (call, Reply::Text(self.controller.format_value(id, value)))
            }
            ToHelper::SaveState { call } => {
                let state = self.controller.save_blob().map(|blob| blob.0);
                if let Some(state) = &state {
                    self.state.clone_from(state);
                    self.changed = false;
                }
                (call, Reply::State(state))
            }
            ToHelper::OpenEditor { call, title } => {
                studio_host_common::become_accessory_app();
                let opened = self
                    .controller
                    .open_editor(&title)
                    .map_err(|error| match error {
                        PluginError::Editor(reason) => reason,
                        error => error.to_string(),
                    });
                self.editor_open = self.controller.editor_open();
                (call, Reply::Editor(opened))
            }
            ToHelper::CloseEditor => {
                self.controller.close_editor();
                return;
            }
            ToHelper::ParamChanged { id, value } => {
                self.controller.host_param_changed(id, value);
                self.changed = true;
                return;
            }
            ToHelper::Desk(desk) => {
                studio_host_common::set_piano_keys(&desk.piano_keys);
                studio_host_common::follow_main_window(desk.main);
                return;
            }
            ToHelper::Create(_) => return,
        };
        self.send(&FromHelper::Reply { call, reply });
    }

    fn idle(&mut self) {
        self.controller.idle();
        let mut changes = Vec::new();
        self.controller.drain_param_changes(&mut changes);
        if !changes.is_empty() {
            self.changed = true;
            self.send(&FromHelper::Params(changes));
        }
        while let Ok(key) = self.keys.try_recv() {
            self.send(&FromHelper::Typed(key));
        }
        let open = self.controller.editor_open();
        let focused = open && self.controller.editor_focused();
        // An editor can change state no parameter shows.
        self.changed |= open || self.editor_open;
        if (open, focused) != (self.editor_open, self.editor_focused) {
            self.editor_open = open;
            self.editor_focused = focused;
            self.send(&FromHelper::Editor { open, focused });
        }
        if self.changed && self.state_sent.elapsed() >= STATE_INTERVAL {
            self.changed = false;
            self.state_sent = Instant::now();
            if let Some(blob) = self.controller.save_blob()
                && blob.0 != self.state
            {
                self.state.clone_from(&blob.0);
                self.send(&FromHelper::State(blob.0));
            }
        }
    }
}

/// Tears the plugin down on the main thread, once the app dropped its
/// processor. Without that in time, the process just ends.
fn finish(audio: JoinHandle<Box<dyn Processor>>, mut controller: Box<dyn Controller>) {
    controller.close_editor();
    let started = Instant::now();
    while !audio.is_finished() {
        if started.elapsed() > EXIT_TIMEOUT {
            sys::exit_now();
        }
        std::thread::sleep(EXIT_POLL);
    }
    drop(audio.join());
    drop(controller);
}
