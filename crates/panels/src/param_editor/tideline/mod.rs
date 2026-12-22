//! Tideline's own editor: a graph with the spectra before and after the EQ,
//! the resting and live response and a draggable node per band, then a chip
//! per band with its live gain, then the controls of the selected band.

mod config;
mod graph;
mod paint;

#[cfg(test)]
mod tests;

use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use studio_plugin::builtin::tideline_view::{self as view, BANDS, BandView, Field};
use studio_plugin::layout::{ParamLayout, Tab};
use studio_plugin::{EqualizerReadout, ParamDescriptor, ProcessorConfig};
use studio_state::AppState;
use studio_ui::ThemeColors;

use super::layout_view::{led, param_text};
use super::config::{BODY_ID, PAGE_ID};
use super::live::LiveParams;
use super::types::ParamEditor;
use config::*;
use graph::Drag;

/// What the editor remembers between renders.
#[derive(Debug, Clone, Default)]
pub(crate) struct TidelineState {
    /// Band whose controls are shown, from 0.
    selected: usize,
    /// The node being dragged, with values not yet in the project.
    drag: Option<Drag>,
}

impl ParamEditor {
    /// Tideline's editor for `params`, whose controls come from `layout`.
    pub(super) fn tideline_body(
        &mut self,
        config: &ProcessorConfig,
        params: &[ParamDescriptor],
        layout: &ParamLayout,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let live = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)
            .and_then(|controller| controller.equalizer())
            .unwrap_or_default();
        let drag = self.tideline.drag;
        let moving = LiveParams::of(cx, self.key);
        let bands = view::bands(&|id| {
            drag.and_then(|drag| drag.value(id))
                .or_else(|| {
                    let held = moving.iter().find(|(held, _)| *held == id);
                    held.map(|(_, value)| *value)
                })
                .or_else(|| config.state.param(id))
                .unwrap_or_else(|| {
                    params
                        .iter()
                        .find(|param| param.id == id)
                        .map_or(0.0, |param| param.default)
                })
        });
        let selected = self.tideline.selected.min(BANDS - 1);
        let mut page = layout
            .tabs
            .get(selected + 1)
            .cloned()
            .unwrap_or_else(|| Tab {
                title: Default::default(),
                sections: Vec::new(),
            });
        page.sections.extend(
            layout
                .tabs
                .get(GLOBAL_PAGE)
                .and_then(|page| page.sections.get(GLOBAL_SECTION))
                .cloned(),
        );
        let graph = self.tideline_graph(bands, &live, selected, colors, cx);
        let chips = self.tideline_chips(&bands, &live, selected, colors, cx);
        let controls = self.page_sections(config, params, &page, layout.width, colors, cx);
        // The graph and chips stay put, like a tab strip; the band's controls
        // scroll, each band on its own scroll.
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap(px(super::config::GAP))
            .child(div().flex_shrink_0().child(graph))
            .child(div().flex_shrink_0().child(chips))
            .child(
                div()
                    .id((BODY_ID, selected))
                    .debug_selector(|| BODY_ID.into())
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(div().debug_selector(|| PAGE_ID.into()).child(controls)),
            )
            .into_any_element()
    }

    /// One chip per band: its switch, number, frequency and live gain.
    fn tideline_chips(
        &self,
        bands: &[BandView; BANDS],
        live: &EqualizerReadout,
        selected: usize,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let freq = |band| view::param_id(band, Field::Frequency);
        let text = param_text(self.key, (0..BANDS).map(freq), cx);
        let chips = bands.iter().enumerate().map(|(index, band)| {
            let gain = live.band_gains.get(index).copied().unwrap_or(0.0);
            let color = band_color(index);
            let heading = div()
                .flex()
                .items_center()
                .gap(px(CHIP_GAP))
                .child(led(
                    (CHIP_LED_ID, index),
                    self.key,
                    view::param_id(index, Field::On),
                    format!("Band {} on", index + 1).into(),
                    f64::from(u8::from(band.on)),
                    colors,
                ))
                .child(div().text_color(color).child((index + 1).to_string()))
                .child(div().flex_1())
                .child(text.get(&freq(index)).cloned().unwrap_or_default());
            div()
                .id((CHIP_ID, index))
                .debug_selector(move || format!("{CHIP_ID}-{index}"))
                .w(px(CHIP_WIDTH))
                .p(px(CHIP_PADDING))
                .flex()
                .flex_col()
                .gap(px(CHIP_GAP))
                .rounded(px(GRAPH_CORNER))
                .border_1()
                .border_color(if index == selected {
                    color
                } else {
                    colors.border
                })
                .bg(colors.panel)
                .text_xs()
                .cursor_pointer()
                .when(!band.on, |chip| chip.text_color(colors.text_muted))
                .child(heading)
                .child(gauge(gain, color, colors))
                .child(div().text_color(colors.text_muted).child(move_text(gain)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tideline.selected = index;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .gap(px(CHIP_GAP))
            .children(chips)
            .into_any_element()
    }
}

/// A bar from the middle: left while the band cuts, right while it boosts.
fn gauge(gain_db: f32, color: gpui::Hsla, colors: ThemeColors) -> AnyElement {
    let half = (CHIP_WIDTH - 2.0 * CHIP_PADDING - 2.0) / 2.0;
    let length = half * (gain_db / GAUGE_SPAN_DB).clamp(-1.0, 1.0);
    div()
        .relative()
        .w_full()
        .h(px(GAUGE_HEIGHT))
        .bg(colors.step_off)
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .left(px(half + length.min(0.0)))
                .w(px(length.abs()))
                .bg(color),
        )
        .into_any_element()
}
