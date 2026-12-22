//! Keeps audio running while devices come and go: replaces a stream that
//! failed, falls back to the default output, and returns to the chosen
//! devices when they are back.

use std::collections::VecDeque;
use std::time::Instant;

use gpui::component::WindowExt as _;
use gpui::component::notification::{Notification, NotificationType};
use gpui::{App, Context, Task, Window};
use studio_engine::StreamFault;
use studio_state::{AppState, ResumePoint};

use super::component::AudioNotice;
use super::config::{
    AUDIO_BACK, AUDIO_FAILED, AUDIO_FELL_BACK, AUDIO_GAVE_UP, AUDIO_PANIC_RESTARTED,
    AUDIO_PANICKED, AUDIO_RESTARTED, AUDIO_UNTIL_BACK, DEVICE_POLL_INTERVAL, MAX_AUTO_RESTARTS,
    NO_AUDIO, RESTART_WINDOW,
};
use super::types::Workspace;
use crate::audio;

/// The audio streams' recovery state.
#[derive(Default)]
pub(super) struct DeviceWatch {
    /// The output device being opened or looked for.
    opening: Option<Task<()>>,
    /// No device could be opened. The playhead waits here for one.
    waiting: Option<ResumePoint>,
    /// When faults last made the stream restart, oldest first.
    restarts: VecDeque<Instant>,
    /// The monitor input being opened again.
    pub(super) monitor: Option<Task<()>>,
    _poll: Option<Task<()>>,
}

/// Why an output stream was opened, for what to tell the user.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reason {
    /// "Restart audio" or new settings.
    Asked,
    /// The stream failed. The panic message comes with `Panicked`.
    Fault(StreamFault, Option<String>),
    /// The chosen device is back.
    Returned,
    /// No device could be opened before.
    Retry,
}

impl DeviceWatch {
    /// Notes an automatic restart. False when too many came too fast, as
    /// with a plugin that crashes every time it renders.
    fn allow_restart(&mut self, now: Instant) -> bool {
        self.restarts
            .retain(|restart| now.duration_since(*restart) < RESTART_WINDOW);
        if self.restarts.len() >= MAX_AUTO_RESTARTS {
            return false;
        }
        self.restarts.push_back(now);
        true
    }
}

impl Workspace {
    /// Starts looking for devices that come back.
    pub(super) fn watch_devices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !audio::running(cx) {
            self.devices.waiting = Some(ResumePoint::default());
        }
        let health = AppState::global(cx).engine.read(cx).health();
        if let Some(missing) = health.missing_device {
            let message = fell_back(&missing, health.device.as_deref().unwrap_or_default());
            // The notification layer exists once the window's root does.
            cx.defer_in(window, move |_, window, cx| {
                notify(NotificationType::Warning, message, window, cx);
            });
        }
        self.devices._poll = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(DEVICE_POLL_INTERVAL).await;
                let polled = this.update_in(cx, |this, window, cx| {
                    this.poll_output(window, cx);
                    this.poll_monitor(cx);
                    this.poll_editor_recording(cx);
                });
                if polled.is_err() {
                    break;
                }
            }
        }));
    }

    fn poll_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.devices.opening.is_some() {
            return;
        }
        if let Some(point) = self.devices.waiting {
            self.reopen_audio(point, Reason::Retry, window, cx);
            return;
        }
        // A take keeps the device it started on.
        if self.take.is_some() {
            return;
        }
        let bridge = AppState::global(cx).engine.read(cx);
        let Some(missing) = bridge.health().missing_device else {
            return;
        };
        let devices = audio::list_devices(cx);
        self.devices.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let back = devices.await.iter().any(|device| device.name == missing);
            let _ = this.update_in(cx, |this, window, cx| {
                this.devices.opening = None;
                if back && this.take.is_none() {
                    this.release_all_live(cx);
                    let point = audio::suspend(cx);
                    this.reopen_audio(point, Reason::Returned, window, cx);
                }
            });
        }));
    }

    /// Replaces a stream that failed.
    pub(super) fn audio_fault(
        &mut self,
        fault: StreamFault,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !audio::initialized(cx) {
            return;
        }
        self.finish_take(window, cx);
        self.release_all_live(cx);
        let panic = AppState::global(cx).engine.read(cx).take_panic();
        if !self.devices.allow_restart(Instant::now()) {
            // A device that stalls, such as a display asleep, may wake up by
            // itself, so its stream stays open.
            if fault != StreamFault::Stalled {
                audio::suspend(cx);
            }
            let message = match panic {
                Some(panic) => format!("{AUDIO_GAVE_UP} {AUDIO_PANICKED} {panic}"),
                None => AUDIO_GAVE_UP.to_owned(),
            };
            self.audio_notice(message, window, cx);
            return;
        }
        tracing::warn!(?fault, "replacing the output stream");
        let mut point = audio::suspend(cx);
        // What crashed the renderer would likely crash it again at once.
        point.playing &= fault != StreamFault::Panicked;
        self.reopen_audio(point, Reason::Fault(fault, panic), window, cx);
    }

    /// Opens the output device again, for "Restart audio" and new settings.
    pub(super) fn restart_audio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !audio::initialized(cx) {
            return;
        }
        self.finish_take(window, cx);
        self.release_all_live(cx);
        let waiting = self.devices.waiting.take();
        self.devices.opening = None;
        self.devices.restarts.clear();
        let suspended = audio::suspend(cx);
        let opened = audio::open_now(cx);
        self.audio_opened(
            opened,
            waiting.unwrap_or(suspended),
            &Reason::Asked,
            window,
            cx,
        );
    }

    fn reopen_audio(
        &mut self,
        point: ResumePoint,
        reason: Reason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let follow_rate = matches!(reason, Reason::Fault(StreamFault::FormatChanged, _));
        let opened = audio::open_in_background(follow_rate, cx);
        // Kept while opening, so "Restart audio" meanwhile has the position.
        self.devices.waiting = Some(point);
        self.devices.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let opened = opened.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.devices.opening = None;
                this.audio_opened(opened, point, &reason, window, cx);
            });
        }));
    }

    fn audio_opened(
        &mut self,
        opened: audio::Opened,
        point: ResumePoint,
        reason: &Reason,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = match opened {
            Ok(started) => started,
            Err(error) => {
                // Playback must not start by itself when a device turns up
                // later.
                self.devices.waiting = Some(ResumePoint {
                    playing: false,
                    ..point
                });
                match reason {
                    Reason::Retry => tracing::debug!(%error, "still without audio"),
                    Reason::Asked => {
                        self.audio_notice(format!("{AUDIO_FAILED}: {error}"), window, cx);
                    }
                    Reason::Fault(..) | Reason::Returned => {
                        self.audio_notice(format!("{NO_AUDIO}: {error}"), window, cx);
                    }
                }
                return;
            }
        };
        self.devices.waiting = None;
        let missing = started.missing_device.clone();
        let device = started.engine.device_name().unwrap_or_default().to_owned();
        let rate = started.engine.sample_rate();
        audio::attach(started, point, cx);
        self.restart_monitor(cx);
        tracing::info!(device, rate, "audio restarted");

        let notice = match (reason, missing) {
            (Reason::Fault(StreamFault::Panicked, panic), _) => Some((
                NotificationType::Error,
                format!(
                    "{AUDIO_PANICKED} {}. {AUDIO_PANIC_RESTARTED}",
                    panic.as_deref().unwrap_or_default()
                ),
            )),
            (_, Some(missing)) => Some((NotificationType::Warning, fell_back(&missing, &device))),
            (Reason::Fault(..), None) => Some((
                NotificationType::Info,
                format!("{AUDIO_RESTARTED} {device} ({rate} Hz)."),
            )),
            (Reason::Returned | Reason::Retry, None) => {
                Some((NotificationType::Info, format!("{AUDIO_BACK} {device}.")))
            }
            (Reason::Asked, None) => None,
        };
        window.remove_notification::<AudioNotice>(cx);
        if let Some((kind, message)) = notice {
            notify(kind, message, window, cx);
        }
    }

    /// Names the device the system moved the stream to.
    pub(super) fn audio_rerouted(&mut self, cx: &mut Context<Self>) {
        if !audio::initialized(cx) {
            return;
        }
        let devices = audio::list_devices(cx);
        cx.spawn(async move |_, cx| {
            let default = devices.await.into_iter().find(|device| device.is_default);
            cx.update(|cx| {
                let bridge = AppState::global(cx).engine.clone();
                bridge.update(cx, |bridge, _| {
                    bridge.set_device_name(default.map(|device| device.name));
                });
            });
        })
        .detach();
    }
}

fn fell_back(missing: &str, device: &str) -> String {
    format!("{missing} {AUDIO_FELL_BACK} {device} {AUDIO_UNTIL_BACK}")
}

fn notify(kind: NotificationType, message: String, window: &mut Window, cx: &mut App) {
    window.push_notification(
        Notification::new()
            .message(message)
            .with_type(kind)
            .id::<AudioNotice>(),
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_stop_when_they_come_too_fast() {
        let mut watch = DeviceWatch::default();
        let start = Instant::now();
        for _ in 0..MAX_AUTO_RESTARTS {
            assert!(watch.allow_restart(start));
        }
        assert!(!watch.allow_restart(start));
        assert!(watch.allow_restart(start + RESTART_WINDOW));
    }
}
