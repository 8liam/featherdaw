//! Waveform strip for the hovered file, or the last auditioned one.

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

    /// The hovered audio file, if any.
    fn hovered_preview(&self, cx: &App) -> Option<Preview> {
        let index = AppState::global(cx).library.read(cx).index();
        let entry = index.entry(self.hovered?)?;
        matches!(entry.kind, EntryKind::Audio(_)).then(|| Preview {
            path: entry.path.clone(),
            name: entry.name.clone().into(),
        })
    }

    pub(super) fn preview_strip(&self, cx: &App) -> Option<AnyElement> {
        let hovered = self.hovered_preview(cx);
        let auditioned = hovered.is_none();
        let preview = hovered.as_ref().or(self.last_preview.as_ref())?;
        let app = AppState::global(cx);
        let colors = theme(cx).colors;
        let samples = app.samples.read(cx);
        let peaks = samples
            .preview_peaks(&preview.path)
            .or_else(|| self.peaks.get(&preview.path));
        // A failed audition belongs to the last auditioned file only.
        let error = samples.preview_error().filter(|_| auditioned);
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
        let wave = div().h(px(PREVIEW_HEIGHT));
        strip = if let Some(error) = error {
            strip.child(div().text_color(colors.meter_high).child(error))
        } else if let Some(peaks) = peaks {
            strip.child(wave.child(Waveform::new("browser-waveform", peaks).color(colors.accent)))
        } else {
            // Keep the height while a hovered file decodes so the list does not jump.
            strip.child(wave)
        };
        Some(strip.into_any_element())
    }
}
