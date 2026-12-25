//! Command sending and state access.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use gpui::{Context, Entity, EventEmitter, Task};
use studio_core::{
    AutomationTarget, EngineCommand, EngineControl, EngineState, PlayMode, ProcessorKey, SamplePool,
};
use studio_engine::{StreamFault, StreamSignals};
use studio_plugin::chain::CableEnds;
use studio_plugin::config::MIN_SAMPLE_RATE;
use studio_plugin::{ParamId, ProcessSetup, Registry};
use studio_project::{PendingStretch, ProcessorHost};

use super::config::{
    ACTIVE_POLL_INTERVAL, DEFAULT_SAMPLE_RATE, DROP_WARNING_INTERVAL, IDLE_POLL_INTERVAL,
    MAX_BLOCK_FRAMES, NO_MONITOR_ROUTES, STALL_TIMEOUT,
};
use super::types::{AutomationCapture, EngineBridge, EngineHealth, Resume, ResumePoint, Stretch};
use crate::app_state::AppState;
use crate::project_store::ProjectStore;
use crate::types::{ChangeScope, EngineEvent, ProjectEvent};
use crate::workspace_state::WorkspaceState;

impl EventEmitter<EngineEvent> for EngineBridge {}

/// A device that reports a nonsense rate still gets processors that run.
fn setup(sample_rate: u32) -> ProcessSetup {
    ProcessSetup {
        sample_rate: sample_rate.max(MIN_SAMPLE_RATE),
        max_block_frames: MAX_BLOCK_FRAMES,
    }
}

impl EngineBridge {
    /// Wraps an engine. `None` runs silently.
    pub fn new(
        engine: Option<Box<dyn EngineControl>>,
        project: &Entity<ProjectStore>,
        workspace: &Entity<WorkspaceState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(project, |bridge, _, event, cx| match event {
                // Song details do not change the sound.
                ProjectEvent::Changed(ChangeScope::Info) | ProjectEvent::Saved => {}
                // Compiled on the next tick, once for any number of edits.
                ProjectEvent::Changed(_) | ProjectEvent::Loaded => {
                    if matches!(event, ProjectEvent::Loaded) {
                        // Keys mean other instruments now, and the take belongs
                        // to the project that is gone.
                        bridge.loading.clear();
                        bridge.launch_capture = None;
                    }
                    bridge.mark_song_dirty();
                    // Without an engine nothing ticks, but editors still need
                    // the instances' parameter lists.
                    if bridge.engine.is_none() {
                        bridge.sync_processors(cx);
                    }
                }
            }),
            cx.observe(workspace, |bridge, _, cx| {
                // A pending song may renumber patterns, so it goes first.
                if !bridge.song_dirty {
                    bridge.sync_transport(cx);
                }
            }),
        ];
        let poll = engine.is_some().then(|| Self::poll(cx));
        let mut processors = ProcessorHost::new(
            Arc::new(Registry::with_builtins()),
            setup(DEFAULT_SAMPLE_RATE),
        );
        processors.defer_analysis();
        let mut bridge = Self {
            engine,
            state: EngineState::default(),
            sample_rate: DEFAULT_SAMPLE_RATE,
            processors,
            project: project.clone(),
            workspace: workspace.clone(),
            song_dirty: true,
            crashed: Vec::new(),
            sent_mode: None,
            sent_pattern: None,
            signals: None,
            attached_at: Instant::now(),
            stalled: false,
            resume: None,
            earlier_xruns: 0,
            missing_device: None,
            device_name: None,
            last_callback: None,
            dropped: 0,
            last_drop_warning: None,
            automation_capture: None,
            launch_capture: None,
            last_tweaked: None,
            sent_monitor_routes: NO_MONITOR_ROUTES,
            stretching: None,
            stretched: Vec::new(),
            analyses: Vec::new(),
            loading: HashMap::new(),
            _poll: poll,
            _subscriptions: subscriptions,
        };
        if bridge.engine.is_none() {
            bridge.sync_processors(cx);
        }
        bridge
    }

    /// The last state read from the engine.
    pub fn state(&self) -> &EngineState {
        &self.state
    }

    /// Queues a command without blocking. It is dropped when there is no engine
    /// or the queue is full.
    ///
    /// The bridge sends `SwapSong`, `SetPlayMode` and `SetCurrentPattern` itself.
    pub fn send(&mut self, command: EngineCommand) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        match &command {
            EngineCommand::Stop | EngineCommand::Pause => self.resume = None,
            EngineCommand::SetPosition(position) => {
                if let Some(resume) = &mut self.resume {
                    resume.point.position = *position;
                }
            }
            _ => {}
        }
        // Previews arrive while stopped, so memory must not wait for a tick.
        engine.collect_garbage();
        self.try_send(command);
    }

    /// Starts playback with the current project and transport settings.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.engine.is_some() && self.sync_song_and_transport(Stretch::Inline, cx) {
            self.send(EngineCommand::Play);
        }
    }

    /// Enters recording after the current song and transport settings are queued.
    /// `count_in_bars` of 0 starts at once; `loop_song` keeps song
    /// playback looping over the time selection while it records.
    pub fn start_recording(
        &mut self,
        count_in_bars: u8,
        loop_song: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.engine.is_some()
            && self.sync_song_and_transport(Stretch::Inline, cx)
            && self.try_send(EngineCommand::StartRecording {
                count_in_bars,
                loop_song,
            })
    }

    /// The most recent callback state, without emitting UI events.
    pub fn recording_position(&mut self) -> Option<studio_core::audio::RecordingPosition> {
        self.engine.as_mut()?.latest_state().recording
    }

    /// Rate samples must be decoded to.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Tells the bridge the device rate. Call right after `AppState::init`, before
    /// any sample is loaded.
    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate;
        self.processors.set_setup(setup(sample_rate));
        self.song_dirty = true;
    }

    /// The instrument and effect instances, for their parameter lists and the
    /// registry of kinds that can be added.
    pub fn processors(&self) -> &ProcessorHost {
        &self.processors
    }

    /// Mutable access to the instances, for saving their state.
    pub fn processors_mut(&mut self) -> &mut ProcessorHost {
        &mut self.processors
    }

    /// Swaps the kinds that can be created, after a plugin scan. Instances
    /// that failed to load are tried again with the new registry.
    pub fn set_registry(&mut self, registry: Arc<Registry>, cx: &mut Context<Self>) {
        self.processors.set_registry(registry);
        self.song_dirty = true;
        if self.engine.is_none() {
            self.sync_processors(cx);
        }
        cx.notify();
    }

    /// Starts an instance again from its last state, such as a crashed
    /// sandboxed plugin. Returns whether there is one.
    pub fn reload_processor(&mut self, key: ProcessorKey, cx: &mut Context<Self>) -> bool {
        if !self.processors.reload(key) {
            return false;
        }
        self.song_dirty = true;
        if self.engine.is_none() {
            self.sync_processors(cx);
        }
        self.check_crashes(cx);
        cx.notify();
        true
    }

    /// Looks for sandboxed plugins that crashed or came back since the last
    /// call and tells the views. Returns whether one crashed.
    pub fn check_crashes(&mut self, cx: &mut Context<Self>) -> bool {
        let mut crashed = Vec::new();
        let mut new = false;
        for (key, reason) in self.processors.crashes() {
            if !self.crashed.contains(&key) {
                tracing::warn!(?key, %reason, "a sandboxed plugin crashed");
                new = true;
            }
            crashed.push(key);
        }
        if new || crashed.len() != self.crashed.len() {
            cx.emit(EngineEvent::CrashesChanged);
            cx.notify();
        }
        self.crashed = crashed;
        new
    }

    /// Sets whether plugins without a sandbox setting of their own run in a
    /// helper process. Those plugins move there, or back, with their state.
    pub fn set_sandbox_default(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut registry = Registry::clone(self.processors.registry());
        if registry.sandbox_default() != on {
            registry.set_sandbox_default(on);
            self.set_registry(Arc::new(registry), cx);
        }
    }

    /// Live parameter change during a knob drag. Record an `Edit` when the
    /// gesture ends, so undo gets one step. A plugin inside a chain is not
    /// automated itself, so its moves are not kept for automation.
    pub fn set_processor_param(&mut self, key: ProcessorKey, param: ParamId, value: f64) {
        if let Some(node) = key.node() {
            if let Some(chain) = self.processors.chain_mut(key) {
                chain.set_node_param(node, param, value);
            }
            return;
        }
        if let Some(slot) = self.processors.slots().get(key) {
            self.send(EngineCommand::SetProcessorParam { slot, param, value });
        }
        self.touch_automation(AutomationTarget::Processor { owner: key, param }, value);
    }

    /// Live gain of a cable in a chain during a drag.
    pub fn set_cable_gain(&mut self, key: ProcessorKey, ends: CableEnds, gain_db: f32) {
        if let Some(chain) = self.processors.chain_mut(key) {
            chain.set_cable_gain(ends, gain_db);
        }
    }

    /// Starts keeping control moves made during song playback, for
    /// automation recording. Drops any earlier unfinished capture.
    pub fn start_automation_capture(&mut self) {
        self.automation_capture = Some(Vec::new());
    }

    /// Stops keeping control moves and hands back the ones kept, in order.
    pub fn finish_automation_capture(&mut self) -> Vec<AutomationCapture> {
        self.automation_capture.take().unwrap_or_default()
    }

    /// Notes a live control move made by the user: it becomes the last
    /// tweaked control, and is recorded as `capture_automation` does.
    pub fn touch_automation(&mut self, target: AutomationTarget, plain: f64) {
        self.last_tweaked = Some(studio_core::LinkTarget::Value(target));
        self.capture_automation(target, plain);
    }

    /// The control the user moved last.
    pub fn last_tweaked(&self) -> Option<studio_core::LinkTarget> {
        self.last_tweaked
    }

    /// Notes a control move. It is kept only while automation is being
    /// captured and the song is playing.
    pub fn capture_automation(&mut self, target: AutomationTarget, plain: f64) {
        let time = self.state.playhead;
        let playing = self.state.playing && self.state.mode == PlayMode::Song;
        if let Some(capture) = self.automation_capture.as_mut()
            && playing
        {
            capture.push(AutomationCapture {
                target,
                time,
                plain,
            });
        }
    }

    /// Live send level during a knob drag. Record the level with
    /// `ProjectStore::set_mixer_send` when the gesture ends.
    pub fn set_mixer_send_level(&mut self, track: u16, to: u16, level: f32) {
        self.last_tweaked = Some(studio_core::LinkTarget::Action(
            studio_core::LinkAction::MixerSend {
                track: studio_core::MixerTrackIndex(track),
                to: studio_core::MixerTrackIndex(to),
            },
        ));
        let target = AutomationTarget::SendLevel {
            track: studio_core::MixerTrackIndex(track),
            to: studio_core::MixerTrackIndex(to),
        };
        self.capture_automation(target, f64::from(level));
        self.send(EngineCommand::SetMixerSendLevel { track, to, level });
    }

    /// Watches the stream behind the engine and reports what fails as
    /// `EngineEvent::DeviceFault`. A device that stops asking for audio is
    /// reported too.
    pub fn set_stream_signals(&mut self, signals: Arc<StreamSignals>) {
        self.signals = Some(signals);
        self.attached_at = Instant::now();
        self.stalled = false;
    }

    /// Names the output device from the settings while another one plays in
    /// its place, for health reports.
    pub fn set_missing_device(&mut self, name: Option<String>) {
        self.missing_device = name;
    }

    /// Underruns since the app started, over every engine.
    pub fn xruns(&self) -> u32 {
        self.earlier_xruns.saturating_add(self.state.xruns)
    }

    /// What the renderer panicked with, after `StreamFault::Panicked`.
    pub fn take_panic(&self) -> Option<String> {
        self.signals.as_ref()?.take_panic()
    }

    /// Names the output device the engine opened, for health reports.
    pub fn set_device_name(&mut self, name: Option<String>) {
        self.device_name = name;
    }

    /// Whether the engine runs and what the master plays, as of the last
    /// poll. Call `tick` first for a fresh reading.
    pub fn health(&self) -> EngineHealth {
        let master = self.state.meters[0];
        EngineHealth {
            attached: self.engine.is_some(),
            device: self.device_name.clone(),
            sample_rate: self.sample_rate,
            since_callback: self.last_callback.map(|at| at.elapsed()),
            master_peak: master.left.max(master.right),
            xruns: self.xruns(),
            missing_device: self.missing_device.clone(),
        }
    }

    /// Lets go of an engine whose stream is about to be closed, and returns
    /// where playback was. The app runs silently, with the playhead in
    /// place, until `replace_engine`.
    pub fn detach_engine(&mut self, cx: &mut Context<Self>) -> ResumePoint {
        // An engine replaced before it played on is still on its way there.
        let point = self.resume.take().map_or(
            ResumePoint {
                position: self.state.playhead,
                playing: self.state.playing,
            },
            |resume| resume.point,
        );
        if self.engine.take().is_none() {
            return point;
        }
        self.earlier_xruns = self.xruns();
        self.state = EngineState {
            mode: self.state.mode,
            playhead: point.position,
            position_seconds: self.state.position_seconds,
            tempo: self.state.tempo,
            ..EngineState::default()
        };
        self.signals = None;
        self.device_name = None;
        self.last_callback = None;
        self._poll = None;
        cx.emit(EngineEvent::TransportChanged);
        cx.emit(EngineEvent::MetersUpdated);
        cx.notify();
        point
    }

    /// Moves a new engine's playhead to `point`, and plays on from there if
    /// it was playing, as soon as the engine has the song. Stopping playback
    /// before that cancels it.
    pub fn resume_at(&mut self, point: ResumePoint) {
        self.resume = Some(Resume {
            point,
            sent_at: None,
        });
    }

    /// Swaps in a new engine. The song, play mode and pattern are sent
    /// again. Follow with `set_sample_rate` and `set_stream_signals`.
    pub fn replace_engine(&mut self, engine: Box<dyn EngineControl>, cx: &mut Context<Self>) {
        self.earlier_xruns = self.xruns();
        self.state.xruns = 0;
        self.engine = Some(engine);
        self.signals = None;
        self.last_callback = None;
        self.song_dirty = true;
        self.processors.reinstall_all();
        self.sent_mode = None;
        self.sent_pattern = None;
        self.sent_monitor_routes = NO_MONITOR_ROUTES;
        self._poll = Some(Self::poll(cx));
    }

    /// Commands lost to a full queue since start.
    pub fn dropped_commands(&self) -> u64 {
        self.dropped
    }

    /// One poll: sends a pending song, frees returned memory, reads the engine
    /// state and emits events for what changed. Returns whether anything is
    /// playing or sounding.
    ///
    /// A timer calls this. A view may also call it from an animation frame to
    /// follow the display, but never from inside a `SampleStore` update.
    pub fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        if self.engine.is_none() {
            return false;
        }
        if self.sync_song_and_transport(Stretch::Background, cx) {
            self.resume_playback();
        }
        self.refresh_state(cx);
        self.check_device(cx);
        self.song_dirty || is_sounding(&self.state)
    }

    fn resume_playback(&mut self) {
        let Some(Resume {
            point,
            sent_at: None,
        }) = self.resume
        else {
            return;
        };
        let callbacks = self
            .engine
            .as_mut()
            .map_or(0, |engine| engine.latest_state().callbacks);
        if self.try_send(EngineCommand::SetPosition(point.position))
            && (!point.playing || self.try_send(EngineCommand::Play))
            && let Some(resume) = &mut self.resume
        {
            resume.sent_at = Some(callbacks);
        }
    }

    pub(crate) fn mark_song_dirty(&mut self) {
        self.song_dirty = true;
    }

    fn poll(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut interval = ACTIVE_POLL_INTERVAL;
            loop {
                cx.background_executor().timer(interval).await;
                let Ok(busy) = this.update(cx, |bridge, cx| bridge.tick(cx)) else {
                    return;
                };
                interval = if busy {
                    ACTIVE_POLL_INTERVAL
                } else {
                    IDLE_POLL_INTERVAL
                };
            }
        })
    }

    /// Returns whether the engine accepted the command.
    pub(super) fn try_send(&mut self, command: EngineCommand) -> bool {
        let Some(engine) = self.engine.as_mut() else {
            return false;
        };
        let Err(error) = engine.send(command) else {
            return true;
        };
        self.dropped += 1;
        let now = Instant::now();
        if self
            .last_drop_warning
            .is_none_or(|last| now.duration_since(last) >= DROP_WARNING_INTERVAL)
        {
            self.last_drop_warning = Some(now);
            tracing::warn!(%error, total = self.dropped, "engine command dropped");
        }
        false
    }

    /// Updates the processor instances and returns the engine commands that
    /// install them.
    fn processor_commands(&mut self, cx: &mut Context<Self>) -> Vec<EngineCommand> {
        let commands = self.processors.sync(self.project.read(cx).project());
        self.analyze_pending(cx);
        commands
    }

    /// Creates the project's processor instances without an engine.
    pub(crate) fn sync_processors(&mut self, cx: &mut Context<Self>) {
        drop(self.processor_commands(cx));
        self.processors.confirm_delivered();
        cx.notify();
    }

    /// Starts stretching, off this thread, the clip buffers the next song
    /// lacks. Returns whether the song must wait for them. The compile after
    /// reads the project as it is then, so edits made meanwhile are kept.
    fn stretch_in_background(&mut self, cx: &mut Context<Self>) -> bool {
        if self.stretching.is_some() {
            return true;
        }
        let Some(state) = cx.try_global::<AppState>() else {
            return false;
        };
        let pending = studio_project::pending_stretches(
            self.project.read(cx).project(),
            state.samples.read(cx).pool(),
        );
        if pending.is_empty() {
            return false;
        }
        let work = cx
            .background_executor()
            .spawn(async move { pending.into_iter().map(PendingStretch::run).collect() });
        self.stretching = Some(cx.spawn(async move |this, cx| {
            let stretched = work.await;
            let _ = this.update(cx, |bridge, _| {
                bridge.stretching = None;
                bridge.stretched = stretched;
                bridge.song_dirty = true;
            });
        }));
        true
    }

    /// Brings the processors up to date, then compiles the project and swaps
    /// it in. Stays dirty if the queue is full, or with `Stretch::Background`
    /// while clip audio is still being stretched.
    fn send_song(&mut self, stretch: Stretch, cx: &mut Context<Self>) {
        if stretch == Stretch::Background && self.stretch_in_background(cx) {
            return;
        }
        let commands = self.processor_commands(cx);
        let changed = !commands.is_empty();
        for command in commands {
            if !self.try_send(command) {
                // The engine may lack an instance the song needs: send all again.
                self.processors.reinstall_all();
                return;
            }
        }
        self.processors.confirm_delivered();
        if changed {
            cx.notify();
        }
        let empty = SamplePool::new();
        let pool = cx
            .try_global::<AppState>()
            .map_or(&empty, |state| state.samples.read(cx).pool());
        let song = studio_project::compile_song(
            self.project.read(cx).project(),
            pool,
            self.processors.slots(),
        );
        if self.try_send(EngineCommand::SwapSong(Box::new(song))) {
            self.song_dirty = false;
            // The song holds them now.
            self.stretched.clear();
        }
        let routes = self.project.read(cx).project().mixer.monitor_routes();
        if self.sent_monitor_routes != routes
            && self.try_send(EngineCommand::SetMonitorRoutes(routes))
        {
            self.sent_monitor_routes = routes;
        }
    }

    pub(super) fn sync_song_and_transport(
        &mut self,
        stretch: Stretch,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.song_dirty {
            self.send_song(stretch, cx);
        }
        !self.song_dirty && self.sync_transport(cx)
    }

    /// Sends the play mode and current pattern when they differ from the engine's.
    fn sync_transport(&mut self, cx: &mut Context<Self>) -> bool {
        let workspace = self.workspace.read(cx);
        let mode = workspace.play_mode;
        let current = workspace.current_pattern;
        let pattern = self
            .project
            .read(cx)
            .project()
            .patterns
            .iter()
            .position(|pattern| pattern.id == current)
            .map(|index| index as u32);

        if self.sent_mode != Some(mode) && self.try_send(EngineCommand::SetPlayMode(mode)) {
            self.sent_mode = Some(mode);
        }
        if let Some(index) = pattern
            && self.sent_pattern != pattern
            && self.try_send(EngineCommand::SetCurrentPattern(index))
        {
            self.sent_pattern = pattern;
        }
        self.sent_mode == Some(mode) && (pattern.is_none() || self.sent_pattern == pattern)
    }

    fn refresh_state(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        engine.collect_garbage();
        let next = engine.latest_state();
        // A callback already running when the commands were sent misses them;
        // the one after it has them.
        if let Some(sent_at) = self.resume.and_then(|resume| resume.sent_at)
            && next.callbacks > sent_at.saturating_add(1)
        {
            self.resume = None;
        }
        let playhead = self
            .resume
            .map_or(next.playhead, |resume| resume.point.position);
        if next.callbacks != self.state.callbacks {
            self.last_callback = Some(Instant::now());
            self.stalled = false;
        }
        let moved = playhead != self.state.playhead;
        let transport = next.playing != self.state.playing
            || next.mode != self.state.mode
            || next.recording.map(|take| take.started_at)
                != self.state.recording.map(|take| take.started_at);
        let levels = next.meters != self.state.meters
            || next.channel_activity != self.state.channel_activity;
        let launches = next.launch != self.state.launch;
        let stopped = self.state.playing && !next.playing;
        self.state.clone_from(next);
        self.state.playhead = playhead;
        self.capture_launches(stopped, cx);

        if launches && !transport {
            cx.notify();
        }
        if transport {
            cx.emit(EngineEvent::TransportChanged);
            cx.notify();
        }
        if moved {
            cx.emit(EngineEvent::PlayheadMoved);
        }
        if levels {
            cx.emit(EngineEvent::MetersUpdated);
        }
    }

    fn check_device(&mut self, cx: &mut Context<Self>) {
        let Some(signals) = &self.signals else {
            return;
        };
        if signals.take_rerouted() {
            cx.emit(EngineEvent::DeviceRerouted);
        }
        let fault = signals.take_fault().or_else(|| {
            let quiet_since = self.last_callback.unwrap_or(self.attached_at);
            let stalled = !self.stalled && quiet_since.elapsed() >= STALL_TIMEOUT;
            stalled.then_some(StreamFault::Stalled)
        });
        if let Some(fault) = fault {
            self.stalled |= fault == StreamFault::Stalled;
            cx.emit(EngineEvent::DeviceFault(fault));
        }
    }
}

fn is_sounding(state: &EngineState) -> bool {
    state.playing
        || state.recording.is_some()
        || state.meters.iter().any(|m| m.left > 0.0 || m.right > 0.0)
        || state.channel_activity.iter().any(|level| *level > 0.0)
}

#[cfg(test)]
pub(crate) mod tests;
