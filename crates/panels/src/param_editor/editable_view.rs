//! A breakpoint curve kept in the processor's blob, drawn on by clicking.

use std::collections::HashMap;

use gpui::{
    AnyElement, DispatchPhase, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Styled as _, canvas, div, px,
};
use studio_core::{Edit, ProcessorKey};
use studio_plugin::layout::{CurveClick, EditableCurve, edit_points};
use studio_plugin::{ParamId, ProcessorConfig};
use studio_ui::{CurveView, ThemeColors};

use super::config::*;
use super::layout_view::{apply, hint};

/// The curve with its playhead, and a layer that turns clicks into edits.
pub(super) fn editable_curve(
    curve: EditableCurve,
    key: ProcessorKey,
    config: &ProcessorConfig,
    defaults: HashMap<ParamId, f64>,
    playhead: Option<f32>,
    colors: ThemeColors,
) -> AnyElement {
    let config = config.clone();
    let value = {
        let config = config.clone();
        let defaults = defaults.clone();
        move |id: ParamId| {
            config
                .state
                .param(id)
                .unwrap_or_else(|| defaults.get(&id).copied().unwrap_or_default())
        }
    };
    let points = (curve.read)(&config.state.blob.0, &value);
    let shown = points.clone();
    let layer = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let (config, points, value) = (config.clone(), points.clone(), value.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered_at(event.position, window)
                {
                    return;
                }
                let width = f32::from(bounds.size.width).max(1.0);
                let height = f32::from(bounds.size.height).max(1.0);
                let x = f32::from(event.position.x - bounds.origin.x) / width;
                let y = 1.0 - f32::from(event.position.y - bounds.origin.y) / height;
                let click = if event.modifiers.alt {
                    CurveClick::Remove
                } else {
                    CurveClick::Place
                };
                let edited = edit_points(&points, [x, y], click);
                if edited == points {
                    return;
                }
                cx.stop_propagation();
                let Some(blob) = (curve.write)(&config.state.blob.0, &value, &edited) else {
                    hint(EDITABLE_FULL.to_owned(), cx);
                    return;
                };
                let mut config = config.clone();
                config.state.blob.0 = blob;
                apply(
                    Edit::SetProcessor {
                        target: key,
                        config,
                    },
                    cx,
                );
            });
        },
    )
    .size_full();
    div()
        .flex()
        .flex_col()
        .gap(px(CONTROL_GAP))
        .child(
            div()
                .relative()
                .w(px(DISPLAY_WIDTH))
                .h(px(EDITABLE_HEIGHT))
                .child(
                    CurveView::new(shown)
                        .colors(colors)
                        .playhead(playhead)
                        .width(px(DISPLAY_WIDTH))
                        .height(px(EDITABLE_HEIGHT)),
                )
                .child(div().absolute().top_0().left_0().size_full().child(layer)),
        )
        .child(
            div()
                .text_xs()
                .line_height(px(NAME_LINE))
                .text_color(colors.text_muted)
                .child(EDITABLE_HINT),
        )
        .into_any_element()
}
