//! Level bar rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::config::*;
use super::types::{BarOrigin, BarTone, LevelBar};
use crate::meter::Orientation;
use crate::theme::theme;

impl RenderOnce for LevelBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx).colors;
        let fill_color = match self.tone {
            BarTone::Accent => colors.accent,
            BarTone::Level => colors.meter_low,
            BarTone::Reduction => colors.meter_high,
        };
        // Start and size of the fill along the track, both 0 to 1, measured
        // from the bottom or the left.
        let (start, size) = match self.origin {
            BarOrigin::Start => (0.0, self.value.clamp(0.0, 1.0)),
            BarOrigin::End => {
                let size = self.value.clamp(0.0, 1.0);
                (1.0 - size, size)
            }
            BarOrigin::Centre => {
                let half = self.value.clamp(-1.0, 1.0) / 2.0;
                (0.5 + half.min(0.0), half.abs())
            }
        };
        let length = self.length.unwrap_or(px(DEFAULT_LENGTH));
        let thickness = self.thickness.unwrap_or(px(DEFAULT_THICKNESS));
        let vertical = self.orientation == Orientation::Vertical;
        let fill = div().absolute().bg(fill_color).map(|fill| {
            if vertical {
                fill.left_0()
                    .w_full()
                    .bottom(relative(start))
                    .h(relative(size))
            } else {
                fill.top_0()
                    .h_full()
                    .left(relative(start))
                    .w(relative(size))
            }
        });
        let mark = (self.origin == BarOrigin::Centre).then(|| {
            div().absolute().bg(colors.text_muted).map(|mark| {
                if vertical {
                    mark.left_0().w_full().bottom(relative(0.5)).h(px(MARK))
                } else {
                    mark.top_0().h_full().left(relative(0.5)).w(px(MARK))
                }
            })
        });
        let track = div()
            .relative()
            .overflow_hidden()
            .rounded(px(CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .child(fill)
            .children(mark);
        if vertical {
            track.w(thickness).h(length)
        } else {
            track.w(length).h(thickness)
        }
    }
}
