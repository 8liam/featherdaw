//! Waveform rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    canvas, div,
};

use super::types::Waveform;
use crate::theme::theme;

impl RenderOnce for Waveform {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(theme(cx).colors.text_muted);
        let frames = self.frames.unwrap_or(0..self.peaks.frames);
        div().id(self.id).size_full().child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    Self::paint(&self.peaks, frames, bounds, color, window);
                },
            )
            .size_full(),
        )
    }
}
