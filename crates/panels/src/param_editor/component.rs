//! The editor: wrapper bar, file rows, then the layout.

use gpui::{
    App, Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window,
    canvas, div, px,
};
use studio_core::ProcessorKey;
use studio_plugin::builtin::{PRISM_ID, TIDELINE_ID, editor_layout, layout_spec};
use studio_plugin::layout::{EditorAccent, LayoutWidth, ParamLayout};
use studio_plugin::{ParamDescriptor, PluginError, Readout};
use studio_state::{AppState, ProjectEvent};
use studio_ui::ThemeColors;

use super::config::*;
use super::layout_view::{dialog_width, is_live, page_height};
use super::live::LiveParams;
use super::prism::{self, PrismState};
use super::types::ParamEditor;
use crate::plugin_sandbox::crash_badge;

impl ParamEditor {
    /// Width of the dialog that shows the editor of `processor`.
    pub fn dialog_width(processor: Option<&str>) -> f32 {
        match processor {
            Some(PRISM_ID) => prism::DIALOG_WIDTH,
            processor => dialog_width(
                processor
                    .and_then(layout_spec)
                    .map_or(LayoutWidth::Medium, |spec| spec.width),
            ),
        }
    }

    /// Opens tab `tab` of the layout.
    pub fn show_tab(&mut self, tab: usize) {
        self.tab = tab;
    }

    /// The editor of `key`, showing its first tab.
    pub fn new(key: ProcessorKey, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, engine) = (app.project.clone(), app.engine.clone());
        Self {
            key,
            title: SharedString::default(),
            room: None,
            top: 0.0,
            live: Default::default(),
            current: None,
            browser: None,
            ab: Default::default(),
            tab: 0,
            layout: None,
            visual: None,
            prism: PrismState::default(),
            tideline: Default::default(),
            slicer: Default::default(),
            slackline: Default::default(),
            weave: Default::default(),
            refresh: None,
            analyzer_refresh: None,
            _subscriptions: [
                cx.subscribe(&project, |this, _, event, cx| {
                    if !matches!(event, ProjectEvent::Saved) {
                        // A drag that ends where it began commits nothing;
                        // its value must not hide a later change, such as
                        // an undo.
                        LiveParams::clear_owner(this.key, cx);
                        cx.notify();
                    }
                }),
                // Instances, and so parameter lists, appear on the bridge's next tick.
                cx.observe(&engine, |_, _, cx| cx.notify()),
                // Pictures follow a control while it is dragged.
                cx.observe_global::<LiveParams>(|_, cx| cx.notify()),
            ],
        }
    }

    /// The layout for `params`, built on first use and again if the list
    /// changes length, as a hosted plugin's may.
    fn layout(&mut self, processor: &str, params: &[ParamDescriptor]) -> &ParamLayout {
        let stale = self
            .layout
            .as_ref()
            .is_none_or(|(count, _)| *count != params.len());
        if stale {
            self.layout = Some((params.len(), editor_layout(processor, params)));
        }
        let (_, layout) = self.layout.get_or_insert_with(Default::default);
        layout
    }
}

impl ParamEditor {
    /// Height the editor may take in all. In a panel too low for `least`
    /// under the rows over the page, the panel scrolls instead.
    fn page_room(&self, least: f32, window: &Window) -> f32 {
        match self.room {
            Some(room) => room.max(self.top + GAP + least),
            None => f32::from(window.viewport_size().height) - DIALOG_CHROME,
        }
    }

    /// Measures the rows over the page for [`Self::page_room`].
    fn top_probe(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let editor = cx.weak_entity();
        let known = self.top;
        canvas(
            move |bounds, _, cx| {
                let top = f32::from(bounds.size.height);
                if (top - known).abs() > FIT_SLACK {
                    cx.defer(move |cx| {
                        let _ = editor.update(cx, |editor, cx| {
                            editor.top = top;
                            cx.notify();
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// Starts or stops the repaint timer a live display needs.
    fn keep_refreshing(&mut self, analyzer: bool, cx: &mut Context<Self>) {
        if !analyzer {
            self.analyzer_refresh = None;
            return;
        }
        if self.analyzer_refresh.is_some() {
            return;
        }
        self.analyzer_refresh = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ANALYZER_REFRESH).await;
                let live = this.update(cx, |this, cx| {
                    if this.live_changed(cx) {
                        cx.notify();
                    }
                });
                if live.is_err() {
                    return;
                }
            }
        }));
    }
}

impl Render for ParamEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme_colors(cx);
        let app = AppState::global(cx);
        let key = self.key;
        let Some(config) = app.project.read(cx).project().processor(key).cloned() else {
            return message(REMOVED.to_owned(), colors);
        };
        let host = app.engine.read(cx).processors();
        let loaded = host.controller(key).map(|controller| {
            let window = controller.has_editor().then(|| controller.editor_open());
            (controller.params().to_vec(), window)
        });
        let readout = host
            .controller(key)
            .and_then(|controller| controller.readout());
        let error = host.error(key).map(|error| match error {
            PluginError::UnknownProcessor(_) => NOT_INSTALLED.to_owned(),
            error => error.to_string(),
        });
        // A layout that shows the gain meters itself takes the place of the
        // row over it.
        let own_meters = loaded.as_ref().is_some_and(|(params, _)| {
            self.layout(config.processor.as_str(), params)
                .has_gain_meters()
        });
        let readout =
            readout.filter(|readout| !(own_meters && matches!(readout, Readout::Gain(_))));
        let window_state = loaded.as_ref().and_then(|(_, window)| *window);
        let bar = self
            .room
            .is_none()
            .then(|| self.wrapper_bar(&config, window_state, colors, cx));
        let browser = self.browser_panel(colors, cx);
        let sampler = self.sampler_row(&config, colors, cx);
        let slicer = self.slicer_rows(&config, colors, cx);
        let slackline = self.slackline_rows(&config, colors, cx);
        let pads = self.pads_row(&config, cx);
        let weave = self.weave_rows(&config, colors, cx);
        let atlas = self.atlas_rows(&config, cx);
        // Prism shows its files on a page of its own editor.
        let wavetables = (config.processor.as_str() != PRISM_ID)
            .then(|| self.wavetable_rows(&config, colors, cx))
            .flatten();
        let visual = self.visual_row(&config, colors, window, cx);
        let readout = readout.map(|readout| self.readout_row(&config, readout, colors, cx));
        let rows: Vec<_> = [
            bar,
            crash_badge(key, cx).map(IntoElement::into_any_element),
            browser,
            sampler,
            slicer,
            slackline,
            pads,
            weave,
            atlas,
            wavetables,
            visual,
            readout,
        ]
        .into_iter()
        .flatten()
        .collect();
        let gap = px(if rows.is_empty() { 0.0 } else { GAP });
        let column = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(self.top_probe(cx))
            .children(rows);
        let Some((params, _)) = loaded else {
            let text = error.unwrap_or_else(|| LOADING.to_owned());
            return column.child(message(text, colors)).into_any_element();
        };
        if params.is_empty() {
            return column
                .child(message(NO_PARAMS.to_owned(), colors))
                .into_any_element();
        }
        // The page takes the editor's accent; the bar over it is the app's.
        let accent = self.layout(config.processor.as_str(), &params).accent;
        let colors = accented(colors, accent);
        if config.processor.as_str() == PRISM_ID {
            self.keep_refreshing(false, cx);
            let body = self.prism_body(&config, &params, colors, cx);
            return column.child(body).into_any_element();
        }
        if config.processor.as_str() == TIDELINE_ID {
            self.keep_refreshing(true, cx);
            let layout = self.layout(TIDELINE_ID, &params).clone();
            let body = self.tideline_body(&config, &params, &layout, colors, cx);
            // As on a laid-out page, the band controls scroll in the room the
            // window leaves, under the graph and chips.
            let room = self.page_room(TIDELINE_MIN_HEIGHT, window);
            return div()
                .flex()
                .flex_col()
                .gap(gap)
                .max_h(px(room))
                .child(column.flex_shrink_0())
                .child(body)
                .into_any_element();
        }
        let selected = self.tab;
        let layout = self.layout(config.processor.as_str(), &params);
        let width = layout.width;
        let titles: Vec<SharedString> = layout
            .tabs
            .iter()
            .map(|tab| SharedString::from(tab.title.to_string()))
            .collect();
        let tab = selected.min(titles.len().saturating_sub(1));
        let Some(page) = layout.tabs.get(tab).cloned() else {
            return column.into_any_element();
        };
        // Every tab gets the height of the tallest, so the dialog and its tab
        // strip stay where they are when the page changes.
        let height = layout
            .tabs
            .iter()
            .map(|tab| page_height(tab, width))
            .fold(0.0, f32::max);
        self.keep_refreshing(is_live(&page), cx);
        let body = self.layout_body(
            &config, &params, titles, tab, &page, width, height, colors, cx,
        );
        // The page takes the room the rows over it leave in the window, and
        // scrolls when that is less than its height.
        let room = self.page_room(height.min(BODY_MIN_HEIGHT), window);
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .max_h(px(room))
            .child(column.flex_shrink_0())
            .child(body)
            .into_any_element()
    }
}

/// `colors` in the accent an editor declares, as the theme shows it.
fn accented(colors: ThemeColors, accent: Option<EditorAccent>) -> ThemeColors {
    match accent {
        Some(EditorAccent::Aqua) => colors.with_accent(colors.aqua),
        None => colors,
    }
}

fn theme_colors(cx: &App) -> ThemeColors {
    studio_ui::theme(cx).colors
}

pub(super) fn message(text: String, colors: ThemeColors) -> gpui::AnyElement {
    div()
        .text_sm()
        .text_color(colors.text_muted)
        .child(text)
        .into_any_element()
}
