//! Output monitor: horizontal stereo peak bars for the master track.

use gpui::component::tooltip::Tooltip;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_core::MixerTrackIndex;
use studio_state::{AppState, EngineEvent};
use studio_ui::{Meter, Orientation, theme};

use super::config::{MONITOR_BAR_LENGTH, MONITOR_HINT, MONITOR_WIDTH, RECESS_CORNER, ROW_HEIGHT};
use super::types::OutputMonitor;

impl OutputMonitor {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        cx.subscribe(&engine, |_, _, event, cx| {
            if matches!(event, EngineEvent::MetersUpdated) {
                cx.notify();
            }
        })
        .detach();
        Self
    }
}

impl Render for OutputMonitor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let peak = AppState::global(cx).engine.read(cx).state().meters
            [usize::from(MixerTrackIndex::MASTER.0)];
        div()
            .id("output-monitor")
            .w(px(MONITOR_WIDTH))
            .h(px(ROW_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RECESS_CORNER))
            .bg(theme(cx).colors.background)
            .child(
                Meter::new("output-monitor-peak", peak)
                    .orientation(Orientation::Horizontal)
                    .length(px(MONITOR_BAR_LENGTH)),
            )
            .tooltip(|window, cx| Tooltip::new(MONITOR_HINT).build(window, cx))
    }
}
