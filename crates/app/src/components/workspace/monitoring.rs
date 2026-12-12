//! Starts and stops the live input stream as mixer tracks monitor.

use gpui::Context;
use studio_core::{EngineCommand, MonitorInput};
use studio_state::AppState;

use super::config::MONITOR_FAILED;
use super::types::Workspace;
use crate::audio::{self, monitor::MonitorStream};

impl Workspace {
    /// Opens the input stream when a track starts monitoring and closes it
    /// when none does. The engine reads which tracks hear it from the song.
    pub(super) fn sync_monitor(&mut self, cx: &mut Context<Self>) {
        let wanted = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .mixer
            .tracks
            .iter()
            .any(|track| track.monitoring());
        match (wanted, self.monitor.is_some()) {
            (true, false) => match MonitorStream::start(&audio::settings(cx)) {
                Ok((stream, ring)) => {
                    self.monitor = Some(stream);
                    let input = MonitorInput(Box::new(ring));
                    self.send(EngineCommand::SetMonitorInput(Some(input)), cx);
                }
                Err(error) => {
                    let message = format!("{MONITOR_FAILED} {error}");
                    AppState::global(cx)
                        .workspace
                        .clone()
                        .update(cx, |state, cx| state.set_hint(message, cx));
                }
            },
            (false, true) => {
                self.send(EngineCommand::SetMonitorInput(None), cx);
                self.monitor = None;
            }
            _ => {}
        }
    }
}
