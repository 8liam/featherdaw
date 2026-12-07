//! Loading and previewing samples.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Context, Entity, Task};
use studio_core::{SampleBuffer, SampleId, SamplePool, WaveformPeaks};

use super::types::SampleStore;
use crate::engine_bridge::EngineBridge;
use crate::error::StateError;
use crate::project_store::ProjectStore;

impl SampleStore {
    /// An empty store.
    pub fn new(
        _project: &Entity<ProjectStore>,
        _engine: &Entity<EngineBridge>,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            pool: SamplePool::new(),
            peaks: Default::default(),
        }
    }

    /// Decodes a file in the background and returns its id.
    pub fn load(
        &mut self,
        _path: PathBuf,
        _cx: &mut Context<Self>,
    ) -> Task<Result<SampleId, StateError>> {
        // STUB(A): dedupe, decode, compute peaks and insert into the pool.
        Task::ready(Err(StateError::NotImplemented))
    }

    /// Decoded audio of a loaded sample.
    pub fn buffer(&self, id: SampleId) -> Option<Arc<SampleBuffer>> {
        self.pool.get(id).cloned()
    }

    /// Waveform peaks of a loaded sample.
    pub fn peaks(&self, id: SampleId) -> Option<Arc<WaveformPeaks>> {
        self.peaks.get(&id).cloned()
    }

    /// Auditions a file. `full` plays past the short preview length.
    pub fn preview(&mut self, _path: PathBuf, _full: bool, _cx: &mut Context<Self>) {
        // STUB(A): decode and send a preview command.
    }

    /// Every decoded buffer.
    pub fn pool(&self) -> &SamplePool {
        &self.pool
    }
}
