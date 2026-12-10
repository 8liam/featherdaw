//! Waveforms of hovered files, decoded in the background and kept in memory.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::Context;
use studio_core::WaveformPeaks;
use studio_library::{EntryId, EntryKind};
use studio_state::AppState;

use super::config::{HOVER_DECODE_DELAY, HOVER_PEAKS_CACHED};
use super::types::Browser;

/// The most recently decoded waveforms, newest last.
#[derive(Default)]
pub(crate) struct HoverPeaks {
    cached: VecDeque<(PathBuf, Arc<WaveformPeaks>)>,
    loading: Option<PathBuf>,
}

impl HoverPeaks {
    pub(super) fn get(&self, path: &Path) -> Option<Arc<WaveformPeaks>> {
        self.cached
            .iter()
            .find(|(cached, _)| cached == path)
            .map(|(_, peaks)| peaks.clone())
    }

    fn insert(&mut self, path: PathBuf, peaks: Arc<WaveformPeaks>) {
        self.cached.retain(|(cached, _)| *cached != path);
        if self.cached.len() >= HOVER_PEAKS_CACHED {
            self.cached.pop_front();
        }
        self.cached.push_back((path, peaks));
    }
}

impl Browser {
    /// Tracks the row under the pointer and decodes its waveform after a short delay.
    pub(super) fn hover(&mut self, id: EntryId, hovered: bool, cx: &mut Context<Self>) {
        if !hovered {
            if self.hovered == Some(id) {
                self.hovered = None;
                cx.notify();
            }
            return;
        }
        let app = AppState::global(cx);
        let Some(entry) = app.library.read(cx).index().entry(id) else {
            return;
        };
        if !matches!(entry.kind, EntryKind::Audio(_)) {
            return;
        }
        let path = entry.path.clone();
        let known = self.peaks.get(&path).is_some()
            || app.samples.read(cx).preview_peaks(&path).is_some()
            || self.peaks.loading.as_ref() == Some(&path);
        let rate = app.engine.read(cx).sample_rate();
        if self.hovered != Some(id) {
            self.hovered = Some(id);
            cx.notify();
        }
        if known {
            return;
        }
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(HOVER_DECODE_DELAY).await;
            let still_hovered = this
                .update(cx, |browser, _| {
                    let current = browser.hovered == Some(id) && browser.peaks.loading.is_none();
                    if current {
                        browser.peaks.loading = Some(path.clone());
                    }
                    current
                })
                .unwrap_or(false);
            if !still_hovered {
                return;
            }
            let file = path.clone();
            let decoded = executor
                .spawn(async move {
                    studio_media::decode_file(&file, rate)
                        .map(|buffer| Arc::new(studio_media::compute_peaks(&buffer)))
                })
                .await;
            let _ = this.update(cx, |browser, cx| {
                browser.peaks.loading = None;
                match decoded {
                    Ok(peaks) => browser.peaks.insert(path, peaks),
                    Err(error) => {
                        tracing::debug!(%error, path = %path.display(), "no hover waveform");
                    }
                }
                // The pointer may have moved on while this file was decoding.
                if let Some(next) = browser.hovered {
                    browser.hover(next, true, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peaks() -> Arc<WaveformPeaks> {
        Arc::new(WaveformPeaks::default())
    }

    #[test]
    fn the_cache_keeps_the_newest_waveforms() {
        let mut cache = HoverPeaks::default();
        for index in 0..=HOVER_PEAKS_CACHED {
            cache.insert(PathBuf::from(format!("/s/{index}.wav")), peaks());
        }
        assert!(cache.get(Path::new("/s/0.wav")).is_none());
        assert!(cache.get(Path::new("/s/1.wav")).is_some());
        let newest = format!("/s/{HOVER_PEAKS_CACHED}.wav");
        assert!(cache.get(Path::new(&newest)).is_some());
        cache.insert(PathBuf::from("/s/1.wav"), peaks());
        assert_eq!(cache.cached.len(), HOVER_PEAKS_CACHED);
        assert_eq!(
            cache.cached.back().map(|(path, _)| path.clone()),
            Some("/s/1.wav".into())
        );
    }
}
