//! A curve whose points are dragged to edit it, such as the ducker's
//! custom shape. Each point moves two parameters: the engine hears every
//! step of the drag, and the project gets both values as one undo step on
//! release.

use gpui::{AnyElement, App, IntoElement as _, px};
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::layout::CurveHandle;
use studio_plugin::{ParamDescriptor, ParamId};
use studio_ui::{CurveView, ThemeColors};

use super::config::{DISPLAY_HEIGHT, POINT_HANDLES_ID, POINT_MOVE_LABEL, POINT_TEXT_SEPARATOR};
use super::layout_view::{apply, hint, preview_value};
use super::live::LiveParams;

/// A draggable point with the parameters it moves.
#[derive(Debug, Clone)]
pub(super) struct PointParams {
    pub(super) x: ParamDescriptor,
    pub(super) y: ParamDescriptor,
}

impl PointParams {
    /// The descriptors of `handle`, if both are known.
    pub(super) fn of(
        handle: CurveHandle,
        find: impl Fn(ParamId) -> Option<ParamDescriptor>,
    ) -> Option<Self> {
        Some(Self {
            x: find(handle.x)?,
            y: find(handle.y)?,
        })
    }

    /// Where the point sits, `x` and `y` in 0 to 1, from the values.
    pub(super) fn position(&self, value: impl Fn(ParamId) -> f64) -> [f32; 2] {
        [&self.x, &self.y].map(|param| param.to_normalized(value(param.id)) as f32)
    }

    /// The parameter values that put the point at `at`.
    pub(super) fn values(&self, [x, y]: [f32; 2]) -> [(ParamId, f64); 2] {
        [(&self.x, x), (&self.y, y)]
            .map(|(param, at)| (param.id, param.from_normalized(f64::from(at))))
    }
}

/// `curve` with a draggable dot for each of `points`.
pub(super) fn point_curve(
    key: ProcessorKey,
    curve: Vec<[f32; 2]>,
    points: Vec<PointParams>,
    value: impl Fn(ParamId) -> f64,
    playhead: Option<f32>,
    fill: bool,
    colors: ThemeColors,
) -> AnyElement {
    let positions = points.iter().map(|point| point.position(&value)).collect();
    let id = points.first().map_or(0, |point| point.x.id.0 as usize);
    let (moving, letting_go) = (points.clone(), points);
    let view = CurveView::new(curve)
        .colors(colors)
        .playhead(playhead)
        .height(px(DISPLAY_HEIGHT))
        .handles((POINT_HANDLES_ID, id), positions)
        .on_handle_drag(move |index, at, _, cx| {
            if let Some(point) = moving.get(index) {
                drag(key, point, at, cx);
            }
        })
        .on_handle_release(move |index, at, _, cx| {
            if let Some(point) = letting_go.get(index) {
                commit(key, point, at, cx);
            }
        });
    if fill { view.fill_height() } else { view }.into_any_element()
}

/// Moves the engine and the picture to the point at `at`, and names it.
fn drag(key: ProcessorKey, point: &PointParams, at: [f32; 2], cx: &mut App) {
    let shown: Vec<String> = [&point.x, &point.y]
        .into_iter()
        .zip(point.values(at))
        .filter_map(|(param, (_, value))| preview_value(key, param, value, cx))
        .collect();
    if !shown.is_empty() {
        hint(shown.join(POINT_TEXT_SEPARATOR), cx);
    }
}

/// Saves the point at `at` as one undo step.
fn commit(key: ProcessorKey, point: &PointParams, at: [f32; 2], cx: &mut App) {
    let edits = point
        .values(at)
        .map(|(param, value)| {
            LiveParams::clear(key, param, cx);
            Edit::SetProcessorParam {
                target: key,
                param,
                value: Some(value),
            }
        })
        .to_vec();
    apply(
        Edit::Batch {
            label: EditLabel(POINT_MOVE_LABEL.into()),
            edits,
        },
        cx,
    );
}

#[cfg(test)]
mod tests {
    use studio_plugin::{ParamCurve, ParamUnit};

    use super::*;

    fn point() -> PointParams {
        let param = |id, range, curve| {
            ParamDescriptor::continuous(id, "p", range, range.0, ParamUnit::None, curve)
        };
        PointParams {
            x: param(10, (0.0, 1.0), ParamCurve::Linear),
            y: param(11, (-60.0, 0.0), ParamCurve::Linear),
        }
    }

    #[test]
    fn a_drag_maps_to_the_two_parameter_values() {
        let point = point();
        assert_eq!(
            point.values([0.25, 0.5]),
            [(ParamId(10), 0.25), (ParamId(11), -30.0)]
        );
        // Off the plot holds at the ends of each range.
        assert_eq!(
            point.values([1.5, -1.0]),
            [(ParamId(10), 1.0), (ParamId(11), -60.0)]
        );
    }

    #[test]
    fn a_point_sits_where_its_values_put_it() {
        let point = point();
        let value = |id: ParamId| if id == ParamId(10) { 0.75 } else { -15.0 };
        assert_eq!(point.position(value), [0.75, 0.75]);
        let back = point.values(point.position(value));
        assert_eq!(back, [(ParamId(10), 0.75), (ParamId(11), -15.0)]);
    }
}
