//! Step strip painting.

use gpui::{Bounds, Pixels, Window, fill, point, px, size};

use super::config::*;
use super::types::StripStep;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    steps: &[StripStep],
    colors: ThemeColors,
    window: &mut Window,
) {
    if steps.is_empty() {
        return;
    }
    let left = bounds.origin.x + px(INSET);
    let top = bounds.origin.y + px(INSET);
    let width = bounds.size.width - px(INSET * 2.0);
    let height = bounds.size.height - px(INSET * 2.0);
    let bars = height - px(LANE_HEIGHT);
    let column = width / steps.len() as f32;
    let bar_width = (column - px(STEP_GAP)).max(px(1.0));
    for (index, step) in steps.iter().enumerate() {
        let x = left + column * index as f32;
        if index % BEAT_STEPS == 0 && index > 0 {
            window.paint_quad(fill(
                Bounds::new(point(x - px(STEP_GAP / 2.0), top), size(px(1.0), height)),
                colors.grid_beat,
            ));
        }
        let alpha = if step.active { 1.0 } else { INACTIVE_ALPHA };
        let slot = if (index / BEAT_STEPS).is_multiple_of(2) {
            colors.step_off
        } else {
            colors.step_off_alt
        };
        window.paint_quad(fill(
            Bounds::new(point(x, top), size(bar_width, bars)),
            slot.opacity(alpha),
        ));
        let lit = (bars * step.level.clamp(0.0, 1.0)).max(px(MIN_BAR));
        let color = if step.on {
            if step.accent {
                colors.step_on_alt
            } else {
                colors.step_on
            }
        } else {
            colors.muted
        };
        window.paint_quad(fill(
            Bounds::new(point(x, top + bars - lit), size(bar_width, lit)),
            color.opacity(if step.on {
                alpha
            } else {
                alpha * INACTIVE_ALPHA
            }),
        ));
        let lane = top + bars + px((LANE_HEIGHT - DOT) / 2.0);
        if step.accent && step.on {
            window.paint_quad(
                fill(
                    Bounds::new(
                        point(x + (bar_width - px(DOT)) / 2.0, lane),
                        size(px(DOT), px(DOT)),
                    ),
                    colors.accent.opacity(alpha),
                )
                .corner_radii(px(DOT / 2.0)),
            );
        }
        if step.slide && step.on {
            window.paint_quad(fill(
                Bounds::new(
                    point(x + bar_width / 2.0, lane + px((DOT - TIE_HEIGHT) / 2.0)),
                    size(column, px(TIE_HEIGHT)),
                ),
                colors.text_muted.opacity(alpha),
            ));
        }
    }
}
