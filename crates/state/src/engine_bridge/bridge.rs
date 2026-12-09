//! Command sending and state access.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use gpui::{Context, Entity, EventEmitter, Task};
use studio_core::{EngineCommand, EngineControl, EngineState, SamplePool};

use super::config::{
    ACTIVE_POLL_INTERVAL, DEFAULT_SAMPLE_RATE, DEVICE_ERROR_MESSAGE, DROP_WARNING_INTERVAL,
    IDLE_POLL_INTERVAL,
};
use super::types::EngineBridge;
use crate::app_state::AppState;
use crate::project_store::ProjectStore;
use crate::types::{EngineEvent, ProjectEvent};
use crate::workspace_state::WorkspaceState;

impl EventEmitter<EngineEvent> for EngineBridge {}

impl EngineBridge {
    /// Wraps an engine. `None` runs silently.
    pub fn new(
        engine: Option<Box<dyn EngineControl>>,
        project: &Entity<ProjectStore>,
        workspace: &Entity<WorkspaceState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(project, |bridge, _, event, _| match event {
                // Compiled on the next tick, once for any number of edits.
                ProjectEvent::Changed(_) | ProjectEvent::Loaded => bridge.mark_song_dirty(),
                ProjectEvent::Saved => {}
            }),
            cx.observe(workspace, |bridge, _, cx| {
                // A pending song may renumber patterns, so it goes first.
                if !bridge.song_dirty {
                    bridge.sync_transport(cx);
                }
            }),
        ];
        let poll = engine.is_some().then(|| Self::poll(cx));
        Self {
            engine,
            state: EngineState::default(),
            sample_rate: DEFAULT_SAMPLE_RATE,
            project: project.clone(),
            workspace: workspace.clone(),
            song_dirty: true,
            sent_mode: None,
            sent_pattern: None,
            device_error: None,
            dropped: 0,
            last_drop_warning: None,
            _poll: poll,
            _subscriptions: subscriptions,
        }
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
        // Previews arrive while stopped, so memory must not wait for a tick.
        engine.collect_garbage();
        self.try_send(command);
    }

    /// Starts playback with the current project and transport settings.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.engine.is_some() && self.sync_song_and_transport(cx) {
            self.send(EngineCommand::Play);
        }
    }

    /// Rate samples must be decoded to.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Tells the bridge the device rate. Call right after `AppState::init`, before
    /// any sample is loaded.
    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate;
    }

    /// Watches `EngineHandle::device_error_flag` and reports it as
    /// `EngineEvent::DeviceError`.
    pub fn set_device_error_flag(&mut self, flag: Arc<AtomicBool>) {
        self.device_error = Some(flag);
    }

    /// Swaps in a new engine, for "Restart audio". The song, play mode and
    /// pattern are sent again. Follow with `set_sample_rate` and
    /// `set_device_error_flag`.
    pub fn replace_engine(&mut self, engine: Box<dyn EngineControl>, cx: &mut Context<Self>) {
        self.engine = Some(engine);
        self.device_error = None;
        self.song_dirty = true;
        self.sent_mode = None;
        self.sent_pattern = None;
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
        self.sync_song_and_transport(cx);
        self.refresh_state(cx);
        self.check_device(cx);
        self.song_dirty || is_sounding(&self.state)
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
    fn try_send(&mut self, command: EngineCommand) -> bool {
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

    /// Compiles the project and swaps it in. Stays dirty if the queue is full.
    fn send_song(&mut self, cx: &mut Context<Self>) {
        let empty = SamplePool::new();
        let pool = cx
            .try_global::<AppState>()
            .map_or(&empty, |state| state.samples.read(cx).pool());
        let song = studio_project::compile_song(self.project.read(cx).project(), pool);
        if self.try_send(EngineCommand::SwapSong(Box::new(song))) {
            self.song_dirty = false;
        }
    }

    fn sync_song_and_transport(&mut self, cx: &mut Context<Self>) -> bool {
        if self.song_dirty {
            self.send_song(cx);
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
        let moved = next.playhead != self.state.playhead;
        let transport = next.playing != self.state.playing || next.mode != self.state.mode;
        let levels = next.meters != self.state.meters
            || next.channel_activity != self.state.channel_activity;
        self.state.clone_from(next);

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
        let failed = self
            .device_error
            .as_ref()
            .is_some_and(|flag| flag.swap(false, Ordering::AcqRel));
        if failed {
            cx.emit(EngineEvent::DeviceError(DEVICE_ERROR_MESSAGE.into()));
        }
    }
}

fn is_sounding(state: &EngineState) -> bool {
    state.playing
        || state.meters.iter().any(|m| m.left > 0.0 || m.right > 0.0)
        || state.channel_activity.iter().any(|level| *level > 0.0)
}

#[cfg(test)]
pub(crate) mod tests;
