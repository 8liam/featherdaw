//! Waveform strip for the last auditioned file.

use gpui::{AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _, div, px};
use studio_library::{EntryId, EntryKind};
use studio_state::AppState;
use studio_ui::{Waveform, theme};

use super::config::{PADDING, PREVIEW_HEIGHT};
use super::types::{Browser, Preview};

impl Browser {
    pub(super) fn preview(&mut self, id: EntryId, full: bool, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let Some(entry) = app.library.read(cx).index().entry(id) else {
            return;
        };
        if !matches!(entry.kind, EntryKind::Audio(_)) {
            return;
        }
        let path = entry.path.clone();
        let name = entry.name.clone().into();
        let samples = app.samples.clone();
        samples.update(cx, |samples, cx| samples.preview(path.clone(), full, cx));
        self.last_preview = Some(Preview { path, name });
        self.selected = Some(id);
        cx.notify();
    }

    pub(super) fn preview_strip(&self, cx: &App) -> Option<AnyElement> {
        let preview = self.last_preview.as_ref()?;
        let app = AppState::global(cx);
        let colors = theme(cx).colors;
        let peaks = app
            .project
            .read(cx)
            .project()
            .samples
            .iter()
            .find(|sample| sample.path == preview.path)
            .and_then(|sample| app.samples.read(cx).peaks(sample.id));
        let mut strip = div()
            .px(px(PADDING))
            .py(px(PADDING))
            .bg(colors.panel_header)
            .text_xs()
            .child(
                div()
                    .truncate()
                    .text_color(colors.text_muted)
                    .child(preview.name.clone()),
            );
        if let Some(peaks) = peaks {
            strip = strip.child(
                div()
                    .h(px(PREVIEW_HEIGHT))
                    .child(Waveform::new("browser-waveform", peaks).color(colors.accent)),
            );
        }
        Some(strip.into_any_element())
    }
}
