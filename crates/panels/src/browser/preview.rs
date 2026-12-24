//! Waveform strip for the hovered file, or the last auditioned one.

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement as _, ParentElement as _, Styled as _, div,
    px, relative,
};
use studio_library::{EntryId, EntryKind};
use studio_state::AppState;
use studio_ui::{Waveform, theme};

use super::config::{
    ERROR_LINE_HEIGHT, ERROR_LINES, PREVIEW_FOLDER_SHARE, PREVIEW_HEIGHT, PREVIEW_INSET,
    PREVIEW_NAME_HEIGHT, ROW_GAP,
};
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

    pub(super) fn preview_strip(&self, cx: &Context<Self>) -> Option<AnyElement> {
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
        let mut heading = div()
            .flex()
            .items_center()
            .flex_none()
            .gap(px(ROW_GAP))
            .h(px(PREVIEW_NAME_HEIGHT))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(preview.name.clone()),
            );
        let folder = preview
            .path
            .parent()
            .and_then(|path| path.file_name())
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        heading = heading.child(
            div()
                .flex_shrink_0()
                .max_w(relative(PREVIEW_FOLDER_SHARE))
                .truncate()
                .text_color(colors.text_muted)
                .child(folder),
        );
        // Leaving a hovered row restores the last audition. Only that file is a stable target.
        if auditioned {
            heading = heading.child(Self::favorite_button(
                preview.path.clone(),
                self.is_favorite(&preview.path),
                true,
                cx,
            ));
        }
        let mut strip = div()
            .flex_none()
            .flex()
            .flex_col()
            .h(px(PREVIEW_HEIGHT))
            .px(px(PREVIEW_INSET))
            .pb(px(PREVIEW_INSET))
            .border_t_1()
            .border_color(colors.border)
            .bg(colors.panel_header)
            .text_size(px(11.))
            .child(heading);
        let wave = div()
            .flex_1()
            .min_h_0()
            .rounded(px(studio_ui::CONTROL_CORNER))
            .bg(colors.background)
            .overflow_hidden();
        strip =
            if let Some(error) = error {
                strip.child(
                    div()
                        .line_clamp(ERROR_LINES)
                        .line_height(px(ERROR_LINE_HEIGHT))
                        .text_color(colors.meter_high)
                        .child(error),
                )
            } else if let Some(peaks) = peaks {
                strip.child(wave.child(
                    Waveform::new("browser-waveform", peaks).color(colors.tool_active_glyph),
                ))
            } else {
                // Keep the height while a hovered file decodes so the list does not jump.
                strip.child(wave)
            };
        Some(strip.into_any_element())
    }
}
