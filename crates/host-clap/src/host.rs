//! The host side of the CLAP API: callbacks the plugin can make.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use clack_extensions::audio_ports::{AudioPortRescanFlags, HostAudioPorts, HostAudioPortsImpl};
use clack_extensions::gui::{GuiSize, HostGui, HostGuiImpl};
use clack_extensions::latency::{HostLatency, HostLatencyImpl};
use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::note_ports::{
    HostNotePorts, HostNotePortsImpl, NoteDialects, NotePortRescanFlags,
};
use clack_extensions::params::{
    HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamRescanFlags,
};
use clack_extensions::state::{HostState, HostStateImpl};
use clack_extensions::timer::{HostTimer, HostTimerImpl, TimerId};
use clack_host::prelude::*;

thread_local! {
    /// Set while this thread runs a plugin's audio callbacks.
    static IN_AUDIO_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

/// Marks the current thread as running audio callbacks until dropped.
/// Plugin callbacks that could block, such as logging, check it.
pub(crate) struct AudioScope {
    previous: bool,
}

impl AudioScope {
    pub(crate) fn enter() -> Self {
        Self {
            previous: IN_AUDIO_CALLBACK.replace(true),
        }
    }
}

impl Drop for AudioScope {
    fn drop(&mut self) {
        IN_AUDIO_CALLBACK.set(self.previous);
    }
}

fn in_audio_callback() -> bool {
    IN_AUDIO_CALLBACK.get()
}

/// Type-level bundle of this host's handlers.
pub(crate) struct ClapHost;

impl HostHandlers for ClapHost {
    type Shared<'a> = Shared;
    type MainThread<'a> = MainThread<'a>;
    type AudioProcessor<'a> = ();

    fn declare_extensions(builder: &mut HostExtensions<Self>, _shared: &Self::Shared<'_>) {
        builder
            .register::<HostLog>()
            .register::<HostGui>()
            .register::<HostTimer>()
            .register::<HostParams>()
            .register::<HostLatency>()
            .register::<HostAudioPorts>()
            .register::<HostNotePorts>()
            .register::<HostState>();
    }
}

/// Callbacks any plugin thread may make. Only atomics, so the audio thread
/// never locks.
#[derive(Default)]
pub(crate) struct Shared {
    callback: AtomicBool,
    restart: AtomicBool,
    /// Packed `GuiSize` of the last resize request; 0 when none.
    resize: AtomicU64,
    gui_closed: AtomicBool,
    /// Log messages dropped because they came from the audio thread.
    dropped_logs: AtomicU64,
}

impl Shared {
    /// Whether the plugin asked for `on_main_thread`, clearing the request.
    pub(crate) fn take_callback(&self) -> bool {
        self.callback.swap(false, Ordering::AcqRel)
    }

    /// The size the GUI asked for, clearing the request.
    #[cfg(target_os = "macos")]
    pub(crate) fn take_resize(&self) -> Option<GuiSize> {
        let packed = self.resize.swap(0, Ordering::AcqRel);
        (packed != 0).then(|| GuiSize::unpack_from_u64(packed))
    }

    /// Whether a floating GUI window was closed by the user.
    pub(crate) fn take_gui_closed(&self) -> bool {
        self.gui_closed.swap(false, Ordering::AcqRel)
    }

    /// Log messages dropped on the audio thread since the last call.
    pub(crate) fn take_dropped_logs(&self) -> u64 {
        self.dropped_logs.swap(0, Ordering::AcqRel)
    }

    /// Whether the plugin asked to be restarted, clearing the request.
    pub(crate) fn take_restart(&self) -> bool {
        self.restart.swap(false, Ordering::AcqRel)
    }
}

impl<'a> SharedHandler<'a> for Shared {
    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }

    fn request_process(&self) {}

    fn request_callback(&self) {
        self.callback.store(true, Ordering::Release);
    }
}

impl HostLogImpl for Shared {
    fn log(&self, severity: LogSeverity, message: &str) {
        // The log writer may lock or allocate; the audio thread must not.
        if in_audio_callback() {
            self.dropped_logs.fetch_add(1, Ordering::Relaxed);
            return;
        }
        tracing::debug!(%severity, "clap plugin: {message}");
    }
}

impl HostGuiImpl for Shared {
    fn resize_hints_changed(&self) {}

    fn request_resize(&self, new_size: GuiSize) -> Result<(), HostError> {
        self.resize.store(new_size.pack_to_u64(), Ordering::Release);
        Ok(())
    }

    fn request_show(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn request_hide(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn closed(&self, _was_destroyed: bool) {
        self.gui_closed.store(true, Ordering::Release);
    }
}

impl HostParamsImplShared for Shared {
    fn request_flush(&self) {}
}

/// One timer a plugin registered.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timer {
    pub(crate) id: TimerId,
    pub(crate) period: Duration,
    pub(crate) next: Instant,
}

/// Callbacks made on the main thread.
pub(crate) struct MainThread<'a> {
    _shared: &'a Shared,
    timers: RefCell<Vec<Timer>>,
    next_timer: Cell<u32>,
}

impl<'a> MainThread<'a> {
    pub(crate) fn new(shared: &'a Shared) -> Self {
        Self {
            _shared: shared,
            timers: RefCell::new(Vec::new()),
            next_timer: Cell::new(0),
        }
    }

    /// Ids of timers that are due at `now`, rescheduling them.
    pub(crate) fn due_timers(&self, now: Instant, out: &mut Vec<TimerId>) {
        for timer in self.timers.borrow_mut().iter_mut() {
            if timer.next <= now {
                out.push(timer.id);
                timer.next = now + timer.period;
            }
        }
    }
}

impl<'a> MainThreadHandler<'a> for MainThread<'a> {}

impl HostTimerImpl for MainThread<'_> {
    fn register_timer(&self, period_ms: u32) -> Result<TimerId, HostError> {
        let id = TimerId(self.next_timer.get());
        self.next_timer.set(id.0.wrapping_add(1));
        let period = Duration::from_millis(u64::from(period_ms.max(1)));
        self.timers.borrow_mut().push(Timer {
            id,
            period,
            next: Instant::now() + period,
        });
        Ok(id)
    }

    fn unregister_timer(&self, timer_id: TimerId) -> Result<(), HostError> {
        self.timers
            .borrow_mut()
            .retain(|timer| timer.id != timer_id);
        Ok(())
    }
}

impl HostParamsImplMainThread for MainThread<'_> {
    fn rescan(&self, _flags: ParamRescanFlags) {}

    fn clear(&self, _param_id: ClapId, _flags: ParamClearFlags) {}
}

impl HostLatencyImpl for MainThread<'_> {
    fn changed(&self) {}
}

impl HostAudioPortsImpl for MainThread<'_> {
    fn is_rescan_flag_supported(&self, _flag: AudioPortRescanFlags) -> bool {
        false
    }

    fn rescan(&self, _flags: AudioPortRescanFlags) {}
}

impl HostNotePortsImpl for MainThread<'_> {
    fn supported_dialects(&self) -> NoteDialects {
        NoteDialects::CLAP | NoteDialects::MIDI
    }

    fn rescan(&self, _flags: NotePortRescanFlags) {}
}

impl HostStateImpl for MainThread<'_> {
    fn mark_dirty(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_from_audio_callbacks_are_counted_not_written() {
        let shared = Shared::default();
        shared.log(LogSeverity::Info, "from the UI thread");
        assert_eq!(shared.take_dropped_logs(), 0);
        {
            let _audio = AudioScope::enter();
            shared.log(LogSeverity::Info, "from process");
            {
                let _nested = AudioScope::enter();
            }
            shared.log(LogSeverity::Warning, "still in process");
        }
        shared.log(LogSeverity::Info, "after process");
        assert_eq!(shared.take_dropped_logs(), 2);
        assert_eq!(shared.take_dropped_logs(), 0);
    }
}
