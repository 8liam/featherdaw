//! A wavetable drawn as a stack of receding frames: every frame faint, the
//! one playing bright at its depth, and a rail beside them with a marker at
//! the position.

use gpui::{
    AnyElement, Bounds, IntoElement, ParentElement as _, Pixels, Point, Styled as _, Window,
    canvas, div, fill, point, px, size,
};
use studio_plugin::layout::FrameStack;
use studio_ui::ThemeColors;

use super::config::*;
use super::visual_view::line;

/// The stack in a box at least [`FRAMES_HEIGHT`] tall, taller when it `fills`
/// its cell.
pub(super) fn frame_stack(stack: FrameStack, colors: ThemeColors, fills: bool) -> AnyElement {
    let panel = div()
        .w_full()
        .min_h(px(FRAMES_HEIGHT))
        .rounded(px(FRAMES_CORNER))
        .border_1()
        .border_color(colors.border)
        .overflow_hidden();
    let panel = if fills {
        panel.h_full()
    } else {
        panel.h(px(FRAMES_HEIGHT))
    };
    panel
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| paint(&stack, colors, bounds, window),
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint(stack: &FrameStack, colors: ThemeColors, bounds: Bounds<Pixels>, window: &mut Window) {
    let last = stack.frames.len().saturating_sub(1).max(1) as f32;
    // Back to front, so nearer frames draw over farther ones.
    for (index, cycle) in stack.frames.iter().enumerate().rev() {
        let depth = index as f32 / last;
        let alpha = FRAMES_FRONT_ALPHA + (FRAMES_BACK_ALPHA - FRAMES_FRONT_ALPHA) * depth;
        line(
            &cycle_points(cycle, depth, bounds),
            colors.text_muted.opacity(alpha),
            window,
        );
    }
    let position = stack.position.clamp(0.0, 1.0);
    line(
        &cycle_points(&stack.current, position, bounds),
        colors.accent,
        window,
    );
    let rail = [0.0, 1.0].map(|depth| rail_point(depth, bounds));
    line(&rail, colors.text_muted, window);
    let marker = rail_point(position, bounds);
    let half = px(FRAMES_MARKER / 2.0);
    window.paint_quad(fill(
        Bounds::new(
            point(marker.x - half, marker.y - half),
            size(px(FRAMES_MARKER), px(FRAMES_MARKER)),
        ),
        colors.accent,
    ));
}

/// The zero line of the frame at `depth` (0 front, 1 back): its left end
/// and its width, as shares of the box.
fn frame_line(depth: f32) -> ([f32; 2], f32) {
    let width = 1.0 - 2.0 * FRAMES_INSET - FRAMES_SHIFT[0];
    let left = FRAMES_INSET + FRAMES_SHIFT[0] * depth;
    let front = 1.0 - FRAMES_INSET - FRAMES_SWING;
    ([left, front - FRAMES_SHIFT[1] * depth], width)
}

fn at([x, y]: [f32; 2], bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(
        bounds.origin.x + bounds.size.width * x,
        bounds.origin.y + bounds.size.height * y,
    )
}

fn cycle_points(cycle: &[f32], depth: f32, bounds: Bounds<Pixels>) -> Vec<Point<Pixels>> {
    let ([left, middle], width) = frame_line(depth);
    let last = cycle.len().saturating_sub(1).max(1) as f32;
    cycle
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let x = left + width * index as f32 / last;
            at([x, middle - FRAMES_SWING * sample.clamp(-1.0, 1.0)], bounds)
        })
        .collect()
}

/// The rail runs just right of the frames' ends.
fn rail_point(depth: f32, bounds: Bounds<Pixels>) -> Point<Pixels> {
    let ([left, middle], width) = frame_line(depth);
    at([left + width + FRAMES_RAIL_GAP, middle], bounds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_rail_stay_inside_the_box() {
        for depth in [0.0, 0.5, 1.0] {
            let ([left, middle], width) = frame_line(depth);
            assert!(left > 0.0 && left + width + FRAMES_RAIL_GAP < 1.0);
            assert!(middle - FRAMES_SWING > 0.0 && middle + FRAMES_SWING < 1.0);
        }
    }

    #[test]
    fn the_back_frame_sits_up_and_right_of_the_front_one() {
        let ([front_x, front_y], _) = frame_line(0.0);
        let ([back_x, back_y], _) = frame_line(1.0);
        assert!(back_x > front_x && back_y < front_y);
    }
}
