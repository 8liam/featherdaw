//! Prism's own editor, laid out like a modern wavetable synth: a header
//! with the page tabs, presets and master level, then the OSC, MIX, FX,
//! MATRIX and GLOBAL pages. Every control finds its parameter by name.

mod config;
mod draw;
mod lookup;
mod osc;
mod pages;
mod sources;
mod widgets;

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_plugin::{ParamDescriptor, ProcessorConfig};
use studio_ui::ThemeColors;

pub(crate) use config::DIALOG_WIDTH;
use config::*;
use lookup::ParamIndex;
use widgets::{View, button, knob_cell, row};

use super::layout_view::param_text;
use super::types::ParamEditor;

/// The editor's pages, in tab order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Osc,
    Mix,
    Fx,
    Matrix,
    Global,
}

const PAGES: [Page; PAGE_TITLES.len()] =
    [Page::Osc, Page::Mix, Page::Fx, Page::Matrix, Page::Global];

/// The modulation source shown at the bottom of the OSC page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceTab {
    /// Envelope `n` from 0, the first being the amplitude envelope.
    Env(usize),
    /// LFO `n` from 0.
    Lfo(usize),
    Velo,
    Note,
}

impl Default for SourceTab {
    fn default() -> Self {
        Self::Env(0)
    }
}

/// What the Prism editor remembers between renders.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PrismState {
    pub(crate) page: Page,
    pub(crate) source: SourceTab,
}

impl ParamEditor {
    /// Prism's editor for `params`.
    pub(super) fn prism_body(
        &mut self,
        config: &ProcessorConfig,
        params: &[ParamDescriptor],
        theme: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = View {
            key: self.key,
            config,
            index: ParamIndex::new(params),
            text: param_text(self.key, params.iter().map(|param| param.id), cx),
            theme,
            palette: Palette::of(theme),
            live: super::live::LiveParams::of(cx, self.key),
        };
        let state = self.prism;
        let page = match state.page {
            Page::Osc => div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(osc::top(&view))
                .child(sources::bottom(&view, state.source, cx))
                .into_any_element(),
            Page::Mix => pages::mix(&view),
            Page::Fx => pages::fx(&view),
            Page::Matrix => pages::matrix(&view),
            Page::Global => pages::global(&view, self.wavetable_rows(config, theme, cx)),
        };
        let header = self.prism_header(&view, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .p(px(PADDING))
            .rounded(px(CORNER))
            .bg(view.palette.backdrop)
            .border_1()
            .border_color(view.palette.border)
            .text_color(view.palette.text)
            .child(header)
            .child(
                div()
                    .id(PAGE_ID)
                    .h(px(PAGE_HEIGHT))
                    .overflow_y_scroll()
                    .child(page),
            )
            .into_any_element()
    }

    /// Wordmark, page tabs, the preset with its arrows, and the master level.
    fn prism_header(&self, view: &View<'_>, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.prism.page;
        let tabs =
            row()
                .gap(px(1.0))
                .children(PAGES.iter().zip(PAGE_TITLES).enumerate().map(
                    |(index, (page, title))| {
                        let page = *page;
                        button(
                            (PAGE_TAB_ID, index),
                            title,
                            page == selected,
                            PAGE_TAB_WIDTH,
                            view.theme,
                        )
                        .h(px(TAB_HEIGHT))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.prism.page = page;
                            cx.notify();
                        }))
                    },
                ));
        let preset = row()
            .items_center()
            .child(
                button(PREVIOUS_ID, PREVIOUS, false, ROUTE_WIDTH, view.theme)
                    .aria_label(super::config::PREVIOUS_TOOLTIP)
                    .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx))),
            )
            .child(
                div()
                    .w(px(PRESET_WIDTH))
                    .h(px(BUTTON_HEIGHT))
                    .px(px(PADDING))
                    .rounded(px(CORNER / 2.0))
                    .bg(view.palette.display)
                    .border_1()
                    .border_color(view.palette.border)
                    .text_xs()
                    .truncate()
                    .child(self.preset_label(view.config)),
            )
            .child(
                button(NEXT_ID, NEXT, false, ROUTE_WIDTH, view.theme)
                    .aria_label(super::config::NEXT_TOOLTIP)
                    .on_click(cx.listener(|this, _, _, cx| this.step(1, cx))),
            );
        div()
            .min_h(px(HEADER_HEIGHT))
            .flex()
            .items_center()
            .gap(px(GAP * 2.0))
            .px(px(PADDING))
            .rounded(px(CORNER))
            .bg(view.palette.panel)
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(view.palette.accent)
                    .child(WORDMARK),
            )
            .child(tabs)
            .child(div().flex_1())
            .child(preset)
            .child(knob_cell(view, MASTER_LEVEL, LABEL_MASTER))
            .into_any_element()
    }
}
