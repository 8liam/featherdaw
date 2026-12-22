//! Analyzing the files Filament resynthesizes, off the UI thread. The song
//! goes on with the old sound until a file is done.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{App, Context, Task};
use studio_core::ProcessorKey;
use studio_plugin::PluginError;
use studio_plugin::builtin::analyze_resynthesis;

use super::EngineBridge;
use super::config::{ANALYSIS_REFRESH, ANALYZED, ANALYZING, NOT_ANALYZED};

/// Called with how an analysis ended.
type Done = Box<dyn FnOnce(Result<(), PluginError>, &mut App)>;

/// A file being analyzed.
pub(crate) struct Analysis {
    path: PathBuf,
    /// The share done, 0 to 1, as the bits of an `f32`.
    progress: Arc<AtomicU32>,
    waiting: Vec<Done>,
    /// Repaints the views while it runs.
    _refresh: Task<()>,
}

impl EngineBridge {
    /// How far the analysis of `path` is, 0 to 1, or `None` when none runs.
    pub fn analysis_progress(&self, path: &Path) -> Option<f32> {
        self.analyses
            .iter()
            .find(|analysis| analysis.path == path)
            .map(|analysis| f32::from_bits(analysis.progress.load(Ordering::Relaxed)))
    }

    /// Whether a file is being analyzed.
    pub fn analyzing(&self) -> bool {
        !self.analyses.is_empty()
    }

    /// The file on its way to the instrument at `key`.
    pub fn loading(&self, key: ProcessorKey) -> Option<&Path> {
        self.loading.get(&key).map(PathBuf::as_path)
    }

    /// Analyzes `path` on a background thread, then calls `done`. A file
    /// already on its way is not read twice.
    pub fn analyze(
        &mut self,
        path: PathBuf,
        done: impl FnOnce(Result<(), PluginError>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.start_analysis(path, Some(Box::new(done)), cx);
    }

    /// Analyzes `path` for the instrument at `key`, then calls `done`,
    /// unless another file or project was opened there meanwhile.
    pub fn analyze_for(
        &mut self,
        key: ProcessorKey,
        path: PathBuf,
        done: impl FnOnce(Result<(), PluginError>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.loading.insert(key, path.clone());
        let bridge = cx.weak_entity();
        let wanted = path.clone();
        self.analyze(
            path,
            move |result, cx| {
                let current = bridge.update(cx, |bridge, cx| {
                    let current = bridge.loading(key) == Some(wanted.as_path());
                    if current {
                        bridge.loading.remove(&key);
                        cx.notify();
                    }
                    current
                });
                if current.unwrap_or(false) {
                    done(result, cx);
                }
            },
            cx,
        );
    }

    /// Analyzes the files the last processor sync left waiting.
    pub(crate) fn analyze_pending(&mut self, cx: &mut Context<Self>) {
        for path in self.processors.take_pending() {
            self.start_analysis(path, None, cx);
        }
    }

    fn start_analysis(&mut self, path: PathBuf, done: Option<Done>, cx: &mut Context<Self>) {
        if let Some(running) = self.analyses.iter_mut().find(|known| known.path == path) {
            running.waiting.extend(done);
            return;
        }
        let progress = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let refresh = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ANALYSIS_REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        });
        self.analyses.push(Analysis {
            path: path.clone(),
            progress: Arc::clone(&progress),
            waiting: done.into_iter().collect(),
            _refresh: refresh,
        });
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.into_owned();
        self.hint(format!("{ANALYZING} {name}"), cx);
        cx.notify();
        let file = path.clone();
        let work = cx.background_executor().spawn(async move {
            analyze_resynthesis(&file, &|share| {
                progress.store(share.to_bits(), Ordering::Relaxed);
            })
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let waiting = this.update(cx, |bridge, cx| {
                bridge.hint(
                    match &result {
                        Ok(()) => format!("{ANALYZED} {name}"),
                        Err(error) => format!("{NOT_ANALYZED} {name}: {error}"),
                    },
                    cx,
                );
                bridge.finish_analysis(&path, cx)
            });
            let Ok(waiting) = waiting else {
                return;
            };
            cx.update(|cx| {
                for done in waiting {
                    done(result.clone(), cx);
                }
            });
        })
        .detach();
    }

    /// Lets the instruments that waited for `path` be made, and hands back
    /// who else waits for it.
    fn finish_analysis(&mut self, path: &Path, cx: &mut Context<Self>) -> Vec<Done> {
        let index = self.analyses.iter().position(|known| known.path == path);
        let waiting = index.map_or_else(Vec::new, |index| self.analyses.remove(index).waiting);
        self.mark_song_dirty();
        if self.engine.is_none() {
            self.sync_processors(cx);
        }
        cx.notify();
        waiting
    }

    fn hint(&self, text: String, cx: &mut Context<Self>) {
        self.workspace
            .update(cx, |workspace, cx| workspace.set_hint(text, cx));
    }
}
