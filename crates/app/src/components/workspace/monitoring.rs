//! Starts and stops the live input stream as mixer tracks monitor.

use anyhow::Result;
use gpui::Context;
use studio_core::{EngineCommand, MonitorInput};
use studio_engine::monitor::RingMonitor;
use studio_state::AppState;

use super::config::{INPUT_LOST_MONITORING, MONITOR_FAILED};
use super::types::Workspace;
use crate::audio::{self, monitor::MonitorStream};

impl Workspace {
    /// Opens the input stream when a track starts monitoring and closes it
    /// when none does. The engine reads which tracks hear it from the song.
    pub(super) fn sync_monitor(&mut self, cx: &mut Context<Self>) {
        match (Self::monitor_wanted(cx), self.monitor.is_some()) {
            (true, false) => {
                let opened = audio::monitor_opener(cx)(&audio::settings(cx));
                if let Err(error) = &opened {
                    Self::monitor_hint(format!("{MONITOR_FAILED} {error}"), cx);
                }
                self.attach_monitor(opened, cx);
            }
            (false, true) => {
                self.send(EngineCommand::SetMonitorInput(None), cx);
                self.monitor = None;
            }
            _ => {}
        }
    }

    fn monitor_wanted(cx: &Context<Self>) -> bool {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .mixer
            .tracks
            .iter()
            .any(|track| track.monitoring())
    }

    fn attach_monitor(
        &mut self,
        opened: Result<(MonitorStream, RingMonitor)>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Ok((stream, ring)) = opened else {
            return false;
        };
        self.monitor = Some(stream);
        let input = MonitorInput(Box::new(ring));
        self.send(EngineCommand::SetMonitorInput(Some(input)), cx);
        true
    }

    /// Gives a new engine an input stream of its own: the old one fed the
    /// engine that is gone.
    pub(super) fn restart_monitor(&mut self, cx: &mut Context<Self>) {
        if self.monitor.take().is_some() {
            self.sync_monitor(cx);
        }
    }

    /// Opens the input again after its device went away, off the UI thread,
    /// until it is back.
    pub(super) fn poll_monitor(&mut self, cx: &mut Context<Self>) {
        let lost = self.monitor.as_ref().is_some_and(MonitorStream::lost);
        if !lost || self.devices.monitor.is_some() {
            return;
        }
        let opener = audio::monitor_opener(cx);
        let settings = audio::settings(cx);
        let opened = cx
            .background_executor()
            .spawn(async move { opener(&settings) });
        self.devices.monitor = Some(cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                this.devices.monitor = None;
                // Monitoring may have been turned off, or the engine and its
                // input replaced, while this one opened.
                let still_lost = this.monitor.as_ref().is_some_and(MonitorStream::lost);
                if still_lost && !this.attach_monitor(opened, cx) {
                    Self::monitor_hint(INPUT_LOST_MONITORING.to_owned(), cx);
                }
            });
        }));
    }

    fn monitor_hint(message: String, cx: &mut Context<Self>) {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| state.set_hint(message, cx));
    }
}
