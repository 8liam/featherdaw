//! Sample store types.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Entity, SharedString, Subscription};
use studio_core::{SampleBuffer, SampleId, SamplePool, WaveformPeaks};
use studio_media::PeakCache;

use crate::engine_bridge::EngineBridge;
use crate::project_store::ProjectStore;

/// Owns decoded audio and its peaks.
pub struct SampleStore {
    pub(crate) pool: SamplePool,
    pub(crate) peaks: HashMap<SampleId, Arc<WaveformPeaks>>,
    /// Loaded files by canonical path.
    pub(crate) ids: HashMap<PathBuf, SampleId>,
    /// Project samples asked to load since the project was opened, so a
    /// slow or failed decode is not started again on every edit.
    pub(crate) requested: HashSet<SampleId>,
    pub(crate) project: Entity<ProjectStore>,
    pub(crate) engine: Entity<EngineBridge>,
    /// `None` when the cache directory is unavailable.
    pub(crate) cache: Option<PeakCache>,
    /// Previewed audio, most recent first.
    pub(crate) previews: VecDeque<(PathBuf, Decoded)>,
    /// Why the latest preview could not be played.
    pub(crate) preview_error: Option<SharedString>,
    /// Number of the latest preview request, so a slow decode cannot override it.
    pub(crate) preview_request: u64,
    /// Bumped when the project is replaced.
    pub(crate) generation: u64,
    pub(crate) _subscription: Subscription,
}

/// A file decoded off the UI thread.
#[derive(Clone)]
pub(crate) struct Decoded {
    pub(crate) buffer: Arc<SampleBuffer>,
    pub(crate) peaks: Arc<WaveformPeaks>,
}
