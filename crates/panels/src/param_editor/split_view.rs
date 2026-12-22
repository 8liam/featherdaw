//! A frequency split over the live spectrum with a handle at each
//! crossover. A drag moves one crossover between its neighbours: the engine
//! hears every step, and the project gets the value on release.

use gpui::{AnyElement, App, IntoElement as _, px};
use studio_core::ProcessorKey;
use studio_plugin::layout::{GraphStyle, response_hz, response_x};
use studio_plugin::{ParamDescriptor, ParamId};
use studio_ui::{CurveView, ThemeColors};

use super::config::{ANALYZER_HEIGHT, SPLIT_HANDLE_Y, SPLIT_HANDLES_ID, SPLIT_SPACING};
use super::graph_view::grid;
use super::layout_view::{hint, preview_value, set};
use super::live::LiveParams;

/// The crossovers on show, lowest first, and where their handles sit.
#[derive(Debug, Clone)]
struct Splits {
    params: Vec<ParamDescriptor>,
    x: Vec<f32>,
}

impl Splits {
    /// The value of crossover `index` dragged to `x`, held between its
    /// neighbours.
    fn dragged(&self, index: usize, x: f32) -> Option<(&ParamDescriptor, f64)> {
        let param = self.params.get(index)?;
        let below = index.checked_sub(1).and_then(|below| self.x.get(below));
        let low = below.map_or(0.0, |x| x + SPLIT_SPACING);
        let high = self.x.get(index + 1).map_or(1.0, |x| x - SPLIT_SPACING);
        // Neighbours set too close by hand leave no room: stay above the lower.
        let x = x.min(high).max(low);
        Some((param, param.clamp(response_hz(f64::from(x)))))
    }
}

/// `curve` over `spectrum` with a draggable dot for each of `params`.
pub(super) fn split_curve(
    key: ProcessorKey,
    curve: Vec<[f32; 2]>,
    spectrum: Vec<[f32; 2]>,
    params: Vec<ParamDescriptor>,
    value: impl Fn(ParamId) -> f64,
    fill: bool,
    colors: ThemeColors,
) -> AnyElement {
    let x: Vec<f32> = params
        .iter()
        .map(|param| response_x(value(param.id)) as f32)
        .collect();
    let handles = x.iter().map(|x| [*x, SPLIT_HANDLE_Y]).collect();
    let id = params.first().map_or(0, |param| param.id.0 as usize);
    let moving = Splits { params, x };
    let letting_go = moving.clone();
    let view = CurveView::new(curve)
        .colors(colors)
        .backdrop(spectrum)
        .grid(grid(GraphStyle::Response))
        .height(px(ANALYZER_HEIGHT))
        .handles((SPLIT_HANDLES_ID, id), handles)
        .on_handle_drag(move |index, [x, _], _, cx| {
            if let Some((param, value)) = moving.dragged(index, x)
                && let Some(shown) = preview_value(key, param, value, cx)
            {
                hint(shown, cx);
            }
        })
        .on_handle_release(move |index, [x, _], _, cx| {
            if let Some((param, value)) = letting_go.dragged(index, x) {
                commit(key, param.id, value, cx);
            }
        });
    if fill { view.fill_height() } else { view }.into_any_element()
}

/// Saves the dragged crossover as one undo step.
fn commit(key: ProcessorKey, param: ParamId, value: f64, cx: &mut App) {
    LiveParams::clear(key, param, cx);
    set(key, param, value, cx);
}

#[cfg(test)]
mod tests {
    use studio_plugin::{ParamCurve, ParamUnit};

    use super::*;

    fn splits(hz: &[f64]) -> Splits {
        let params = (0..hz.len() as u32)
            .map(|id| {
                ParamDescriptor::continuous(
                    id,
                    "Crossover",
                    (20.0, 18_000.0),
                    1_000.0,
                    ParamUnit::Hertz,
                    ParamCurve::Logarithmic,
                )
            })
            .collect();
        let x = hz.iter().map(|hz| response_x(*hz) as f32).collect();
        Splits { params, x }
    }

    fn dragged_hz(splits: &Splits, index: usize, x: f32) -> f64 {
        splits.dragged(index, x).expect("a known handle").1
    }

    #[test]
    fn a_drag_follows_the_frequency_axis() {
        let splits = splits(&[200.0, 2_000.0]);
        let hz = dragged_hz(&splits, 0, response_x(400.0) as f32);
        assert!((hz - 400.0).abs() < 0.1, "{hz}");
        assert!(splits.dragged(2, 0.5).is_none());
    }

    #[test]
    fn a_drag_stops_at_the_neighbours_and_the_range() {
        let splits = splits(&[200.0, 2_000.0]);
        let top = dragged_hz(&splits, 0, 1.0);
        assert!((1_550.0..1_600.0).contains(&top), "{top}");
        let bottom = dragged_hz(&splits, 1, 0.0);
        assert!((250.0..256.0).contains(&bottom), "{bottom}");
        assert_eq!(dragged_hz(&splits, 1, 1.0), 18_000.0);
        assert!((dragged_hz(&splits, 0, 0.0) - 20.0).abs() < 1.0e-6);
    }

    #[test]
    fn crossovers_set_on_top_of_each_other_still_drag() {
        let splits = splits(&[1_000.0, 1_000.0, 1_000.0]);
        let hz = dragged_hz(&splits, 1, 0.9);
        assert!((1_250.0..1_270.0).contains(&hz), "{hz}");
    }
}
