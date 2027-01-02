//! Loading and previewing samples.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, AsyncApp, Context, Entity, SharedString, Task};
use studio_core::{
    EngineCommand, PreviewRequest, SampleBuffer, SampleId, SamplePool, SampleRef, WaveformPeaks,
};
use studio_media::{MediaError, PeakCache, compute_peaks, decode_file, decode_file_with_head};

use super::config::{PREVIEW_CACHE_SIZE, PREVIEW_HEAD_SECONDS, PREVIEW_SECONDS};
use super::types::{Decoded, SampleStore};
use crate::engine_bridge::EngineBridge;
use crate::error::StateError;
use crate::project_store::ProjectStore;
use crate::types::ProjectEvent;

impl SampleStore {
    /// An empty store.
    pub fn new(
        project: &Entity<ProjectStore>,
        engine: &Entity<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscription = cx.subscribe(project, |store, _, event, cx| match event {
            ProjectEvent::Loaded => store.reload(cx),
            // Edits made without `load`, such as over the control socket or
            // by undo, can add samples the pool has never decoded.
            ProjectEvent::Changed(_) => store.load_missing(cx),
            ProjectEvent::Saved => {}
        });
        let cache = PeakCache::open()
            .inspect_err(|error| tracing::warn!(%error, "peaks will not be cached"))
            .ok();
        Self {
            pool: SamplePool::new(),
            peaks: HashMap::new(),
            ids: HashMap::new(),
            requested: HashSet::new(),
            project: project.clone(),
            engine: engine.clone(),
            cache,
            previews: VecDeque::new(),
            preview_error: None,
            preview_request: 0,
            generation: 0,
            _subscription: subscription,
        }
    }

    /// Decodes a file in the background and returns its id. A file already loaded
    /// keeps its id. The caller adds the `SampleRef` to the project if the id is
    /// not there yet. Dropping the task cancels the load.
    pub fn load(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<SampleId, StateError>> {
        cx.spawn(async move |this, cx| {
            let canonical = canonicalize(path.clone(), cx).await?;
            let known = this.read_with(cx, |store, _| store.loaded(&canonical));
            if let Ok(Some(id)) = known {
                return Ok(id);
            }
            let decoded = decode(canonical.clone(), &this, cx).await?;
            this.update(cx, |store, cx| {
                // The same file may have finished loading while this one decoded.
                if let Some(id) = store.loaded(&canonical) {
                    return id;
                }
                let id = store.id_for(&path, &canonical, cx);
                store.insert(id, canonical, decoded, cx);
                id
            })
            .map_err(|_| StateError::Media(MediaError::NoAudio))
        })
    }

    /// Decoded audio of a loaded sample.
    pub fn buffer(&self, id: SampleId) -> Option<Arc<SampleBuffer>> {
        self.pool.get(id).cloned()
    }

    /// Auditions `frames` of a loaded sample from frame `start`, as a
    /// playlist clip plays it before stretching. False when the sample is
    /// not loaded or the range is empty.
    pub fn preview_range(&self, id: SampleId, start: usize, frames: usize, cx: &mut App) -> bool {
        let Some(slice) = self
            .pool
            .get(id)
            .and_then(|buffer| slice(buffer, start, frames))
        else {
            return false;
        };
        self.engine.update(cx, |engine, _| {
            engine.send(EngineCommand::Preview(PreviewRequest {
                buffer: Arc::new(slice),
                max_frames: None,
            }));
        });
        true
    }

    /// Auditions audio that is in no file.
    pub fn preview_buffer(&self, buffer: Arc<SampleBuffer>, cx: &mut App) {
        self.play_preview(buffer, true, cx);
    }

    /// Waveform peaks of a loaded sample.
    pub fn peaks(&self, id: SampleId) -> Option<Arc<WaveformPeaks>> {
        self.peaks.get(&id).cloned()
    }

    /// Auditions a file. `full` plays past the short preview length.
    pub fn preview(&mut self, path: PathBuf, full: bool, cx: &mut Context<Self>) {
        self.preview_request += 1;
        self.preview_error = None;
        if let Some(decoded) = self.cached_preview(&path) {
            self.play_preview(decoded.buffer, full, cx);
            return;
        }
        let request = self.preview_request;
        let rate = self.engine.read(cx).sample_rate();
        let file = path.clone();
        let (head, heads) = async_channel::bounded(1);
        let task = cx.background_executor().spawn(async move {
            let buffer = if full {
                decode_file(&file, rate)
            } else {
                decode_file_with_head(&file, rate, PREVIEW_HEAD_SECONDS, |start| {
                    let _ = head.try_send(Arc::new(start));
                })
            };
            buffer.map(|buffer| Decoded {
                peaks: Arc::new(compute_peaks(&buffer)),
                buffer: Arc::new(buffer),
            })
        });
        cx.spawn(async move |this, cx| {
            // A long file plays from its start while the rest decodes. The
            // channel closes without a head for a short or unreadable one.
            let started = heads.recv().await.is_ok_and(|start| {
                let played = this.update(cx, |store, cx| {
                    if store.preview_request == request {
                        store.play_preview(start, full, cx);
                    }
                });
                played.is_ok()
            });
            let result = task.await;
            let _ = this.update(cx, |store, cx| {
                let latest = store.preview_request == request;
                match result {
                    Ok(decoded) => {
                        let buffer = decoded.buffer.clone();
                        store.remember_preview(path, decoded);
                        if latest && !started {
                            store.play_preview(buffer, full, cx);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, path = %path.display(), "could not preview the file");
                        if latest {
                            store.preview_error = Some(error.to_string().into());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Waveform of a recently previewed file.
    pub fn preview_peaks(&self, path: &Path) -> Option<Arc<WaveformPeaks>> {
        self.previews
            .iter()
            .find(|(cached, _)| cached == path)
            .map(|(_, decoded)| decoded.peaks.clone())
    }

    /// Why the latest preview failed.
    pub fn preview_error(&self) -> Option<SharedString> {
        self.preview_error.clone()
    }

    /// Every decoded buffer.
    pub fn pool(&self) -> &SamplePool {
        &self.pool
    }

    /// The id of a file whose audio is in the pool.
    fn loaded(&self, canonical: &Path) -> Option<SampleId> {
        self.ids
            .get(canonical)
            .copied()
            .filter(|id| self.pool.get(*id).is_some())
    }

    /// The project's id for this file, or a new one.
    fn id_for(&mut self, path: &Path, canonical: &Path, cx: &mut Context<Self>) -> SampleId {
        let existing = self
            .project
            .read(cx)
            .project()
            .samples
            .iter()
            .find(|sample| sample.path == path || sample.path == canonical)
            .map(|sample| sample.id);
        existing.unwrap_or_else(|| {
            self.project
                .update(cx, |project, _| project.allocate_sample_id())
        })
    }

    fn insert(&mut self, id: SampleId, path: PathBuf, decoded: Decoded, cx: &mut Context<Self>) {
        // The device rate changed while this one decoded.
        let rate = self.engine.read(cx).sample_rate();
        if rate != 0 && decoded.buffer.sample_rate != rate {
            self.redecode_one(id, path.clone(), cx);
        }
        self.pool.insert(id, decoded.buffer);
        self.peaks.insert(id, decoded.peaks);
        self.ids.insert(path, id);
        // Channels that use this sample can sound now.
        self.engine.update(cx, |engine, _| engine.mark_song_dirty());
        cx.notify();
    }

    /// Decodes every sample again after the engine's rate changed. Until a
    /// sample is done its old buffer plays on, converted by the engine.
    pub fn redecode(&mut self, cx: &mut Context<Self>) {
        self.previews.clear();
        let rate = self.engine.read(cx).sample_rate();
        let stale: Vec<(SampleId, PathBuf)> = self
            .ids
            .iter()
            .filter(|(_, id)| {
                self.pool
                    .get(**id)
                    .is_some_and(|buffer| buffer.sample_rate != rate)
            })
            .map(|(path, id)| (*id, path.clone()))
            .collect();
        for (id, path) in stale {
            self.redecode_one(id, path, cx);
        }
    }

    fn redecode_one(&self, id: SampleId, path: PathBuf, cx: &mut Context<Self>) {
        let generation = self.generation;
        cx.spawn(
            async move |this, cx| match decode(path.clone(), &this, cx).await {
                Ok(decoded) => {
                    let _ = this.update(cx, |store, cx| {
                        if store.generation == generation {
                            store.insert(id, path, decoded, cx);
                        }
                    });
                }
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "a sample keeps its old rate");
                }
            },
        )
        .detach();
    }

    /// Drops everything and decodes the samples of a newly opened project.
    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.pool = SamplePool::new();
        self.peaks.clear();
        self.ids.clear();
        self.requested.clear();
        self.load_missing(cx);
        cx.notify();
    }

    /// Decodes `path` again after its file was replaced. The old audio plays
    /// until the new one is ready.
    pub fn reload_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.previews.retain(|(cached, _)| cached != path);
        let used: Vec<SampleRef> = self
            .project
            .read(cx)
            .project()
            .samples
            .iter()
            .filter(|sample| sample.path == path)
            .cloned()
            .collect();
        for sample in used {
            self.requested.remove(&sample.id);
            self.load_project_sample(sample, cx);
        }
    }

    /// Decodes the project's samples that are neither in the pool nor asked
    /// for since the project was opened. A file that fails is not retried
    /// until the next open.
    fn load_missing(&mut self, cx: &mut Context<Self>) {
        let missing: Vec<SampleRef> = self
            .project
            .read(cx)
            .project()
            .samples
            .iter()
            .filter(|sample| {
                self.pool.get(sample.id).is_none()
                    && !self.requested.contains(&sample.id)
                    && studio_library::packs::relative_reference(&sample.path).is_none()
            })
            .cloned()
            .collect();
        for sample in missing {
            self.load_project_sample(sample, cx);
        }
    }

    /// Loads a sample of the project under the id it was saved with. Does
    /// nothing when that id was already asked for since the project opened.
    pub fn load_project_sample(&mut self, sample: SampleRef, cx: &mut Context<Self>) {
        if !self.requested.insert(sample.id) {
            return;
        }
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            let result: Result<(), StateError> = async {
                let canonical = canonicalize(sample.path.clone(), cx).await?;
                let decoded = decode(canonical.clone(), &this, cx).await?;
                let _ = this.update(cx, |store, cx| {
                    if store.generation == generation {
                        store.insert(sample.id, canonical, decoded, cx);
                    }
                });
                Ok(())
            }
            .await;
            if let Err(error) = result {
                tracing::warn!(%error, path = %sample.path.display(), "could not load a sample");
            }
        })
        .detach();
    }

    fn cached_preview(&mut self, path: &Path) -> Option<Decoded> {
        let index = self
            .previews
            .iter()
            .position(|(cached, _)| cached == path)?;
        let entry = self.previews.remove(index)?;
        let decoded = entry.1.clone();
        self.previews.push_front(entry);
        Some(decoded)
    }

    fn remember_preview(&mut self, path: PathBuf, decoded: Decoded) {
        self.previews.retain(|(cached, _)| *cached != path);
        self.previews.push_front((path, decoded));
        self.previews.truncate(PREVIEW_CACHE_SIZE);
    }

    fn play_preview(&self, buffer: Arc<SampleBuffer>, full: bool, cx: &mut App) {
        let max_frames = (!full).then(|| buffer.sample_rate as usize * PREVIEW_SECONDS as usize);
        self.engine.update(cx, |engine, _| {
            engine.send(EngineCommand::Preview(PreviewRequest {
                buffer,
                max_frames,
            }));
        });
    }
}

/// Frames `start..start + frames` of `buffer`, cut short at its end.
fn slice(buffer: &SampleBuffer, start: usize, frames: usize) -> Option<SampleBuffer> {
    let end = start.saturating_add(frames).min(buffer.frames);
    if start >= end {
        return None;
    }
    let data = (0..usize::from(buffer.channels))
        .flat_map(|channel| {
            let base = channel * buffer.frames;
            buffer.data[base + start..base + end].iter().copied()
        })
        .collect();
    Some(SampleBuffer {
        sample_rate: buffer.sample_rate,
        channels: buffer.channels,
        frames: end - start,
        data,
    })
}

async fn canonicalize(path: PathBuf, cx: &mut AsyncApp) -> Result<PathBuf, StateError> {
    cx.background_executor()
        .spawn(async move { std::fs::canonicalize(path) })
        .await
        .map_err(|error| StateError::Media(MediaError::Io(error)))
}

/// Decodes a file at the engine rate and finds its peaks, off the UI thread.
async fn decode(
    path: PathBuf,
    store: &gpui::WeakEntity<SampleStore>,
    cx: &mut AsyncApp,
) -> Result<Decoded, StateError> {
    let (rate, cache) = store
        .read_with(cx, |store, cx| {
            (store.engine.read(cx).sample_rate(), store.cache.clone())
        })
        .map_err(|_| StateError::Media(MediaError::NoAudio))?;
    cx.background_executor()
        .spawn(async move {
            let buffer = decode_file(&path, rate)?;
            let peaks = match &cache {
                Some(cache) => cache
                    .get_or_compute(&path, &buffer)
                    .inspect_err(|error| tracing::warn!(%error, "peak cache unavailable"))
                    .unwrap_or_else(|_| compute_peaks(&buffer)),
                None => compute_peaks(&buffer),
            };
            Ok(Decoded {
                buffer: Arc::new(buffer),
                peaks: Arc::new(peaks),
            })
        })
        .await
}

#[cfg(test)]
mod tests;
