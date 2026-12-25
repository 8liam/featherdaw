//! Engine bridge types.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Entity, Subscription, Task};
use studio_core::{
    AutomationTarget, EngineControl, EngineState, PlayMode, ProcessorKey, SampleBuffer, Tick,
};
use studio_engine::StreamSignals;
use studio_project::ProcessorHost;

use super::analysis::Analysis;
use crate::project_store::ProjectStore;
use crate::workspace_state::WorkspaceState;

/// Sends commands to the engine and mirrors its state.
pub struct EngineBridge {
    pub(crate) engine: Option<Box<dyn EngineControl>>,
    pub(crate) state: EngineState,
    pub(crate) sample_rate: u32,
    /// Instances of the project's instruments and effects.
    pub(crate) processors: ProcessorHost,
    pub(crate) project: Entity<ProjectStore>,
    pub(crate) workspace: Entity<WorkspaceState>,
    /// The engine's song is out of date.
    pub(crate) song_dirty: bool,
    /// Crashed sandboxed plugins as of the last `check_crashes`.
    pub(crate) crashed: Vec<ProcessorKey>,
    /// Play mode last accepted by the engine.
    pub(crate) sent_mode: Option<PlayMode>,
    /// Pattern index last accepted by the engine.
    pub(crate) sent_pattern: Option<u32>,
    /// What the running stream reports. Empty for engines without a device.
    pub(crate) signals: Option<Arc<StreamSignals>>,
    /// When the stream was attached, for a device that never asks for audio.
    pub(crate) attached_at: Instant,
    /// The current stall was reported.
    pub(crate) stalled: bool,
    /// Where to put a new engine's playhead once it has the song.
    pub(crate) resume: Option<Resume>,
    /// Underruns of the engines before this one.
    pub(crate) earlier_xruns: u32,
    /// The output device from the settings, when another one plays instead.
    pub(crate) missing_device: Option<String>,
    /// Name of the output device the engine opened.
    pub(crate) device_name: Option<String>,
    /// When the engine's callback count last moved.
    pub(crate) last_callback: Option<Instant>,
    /// Commands lost to a full queue.
    pub(crate) dropped: u64,
    pub(crate) last_drop_warning: Option<Instant>,
    /// Control moves recorded during playback, while automation recording
    /// is on. Kept on the UI thread, so the audio thread never sees it.
    pub(crate) automation_capture: Option<Vec<AutomationCapture>>,
    /// Launches being recorded into the playlist.
    pub(crate) launch_capture: Option<super::launches::LaunchCapture>,
    /// The control the user moved last, for "Link to controller" on the
    /// last tweaked control.
    pub(crate) last_tweaked: Option<studio_core::LinkTarget>,
    /// Monitor routes last accepted by the engine.
    pub(crate) sent_monitor_routes: studio_core::MonitorRoutes,
    /// Clip buffers being stretched in the background for the next song.
    /// The song stays dirty until it ends.
    pub(crate) stretching: Option<Task<()>>,
    /// The buffers made last, held until a song that plays them is sent.
    pub(crate) stretched: Vec<Arc<SampleBuffer>>,
    /// Files being analyzed for instruments that resynthesize them.
    pub(crate) analyses: Vec<Analysis>,
    /// The file asked for last at each instrument, until it is analyzed.
    pub(crate) loading: HashMap<ProcessorKey, PathBuf>,
    pub(crate) _poll: Option<Task<()>>,
    pub(crate) _subscriptions: [Subscription; 2],
}

/// Where a song compile makes clip audio the stretch cache lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stretch {
    /// On a background thread first; the song waits for it. For the poll.
    Background,
    /// Inside the compile, so the song is sent now. For play and record.
    Inline,
}

/// One control move made while automation was being recorded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationCapture {
    /// The control.
    pub target: AutomationTarget,
    /// Song playhead when it moved.
    pub time: Tick,
    /// Its new plain value: gain, pan, BPM or parameter value.
    pub plain: f64,
}

/// Where playback was when the engine went away.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumePoint {
    /// The playhead.
    pub position: Tick,
    /// Whether the transport was running.
    pub playing: bool,
}

/// A resume on its way to a new engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Resume {
    pub(crate) point: ResumePoint,
    /// The engine's callback count when the commands were sent, once they
    /// were.
    pub(crate) sent_at: Option<u64>,
}

/// How the audio engine is doing, as of the last poll.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineHealth {
    /// Whether an engine is attached. False when the app runs without audio.
    pub attached: bool,
    /// Output device name, when known.
    pub device: Option<String>,
    /// Rate the device runs at.
    pub sample_rate: u32,
    /// Time since the device last asked for audio, if it ever did.
    pub since_callback: Option<Duration>,
    /// Loudest master channel peak, linear.
    pub master_peak: f32,
    /// Underruns since the app started.
    pub xruns: u32,
    /// The output device from the settings, when it is not there and the
    /// system default plays instead.
    pub missing_device: Option<String>,
}
