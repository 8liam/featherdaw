//! What an editor's live displays read, so they repaint only when it moves.

use gpui::App;
use studio_plugin::layout::CurvePoints;
use studio_plugin::visual::MeterReading;
use studio_plugin::{EqualizerReadout, Readout};
use studio_state::AppState;

use super::types::ParamEditor;

/// The live values of one processor.
#[derive(Debug, Default, PartialEq)]
pub struct LiveView {
    spectrum: Option<CurvePoints>,
    equalizer: Option<EqualizerReadout>,
    meters: Option<MeterReading>,
    readout: Option<Readout>,
}

impl ParamEditor {
    /// Whether the live values moved since the last call.
    pub(super) fn live_changed(&mut self, cx: &App) -> bool {
        let live = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(self.key)
            .map_or_else(LiveView::default, |controller| LiveView {
                spectrum: controller.spectrum(),
                equalizer: controller.equalizer(),
                meters: controller.meters(),
                readout: controller.readout(),
            });
        let changed = self.live != live;
        self.live = live;
        changed
    }
}
