//! The UI-thread half in the app: parameters, value texts, state and the
//! editor of a sandboxed plugin, over the control socket.

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use studio_host_common::TypedKey;
use studio_plugin::{
    Controller, ParamChange, ParamDescriptor, ParamId, PluginError, SandboxStatus, StateBlob,
};

use super::config::{
    CALL_TIMEOUT, ENDED, EXIT_POLL, EXIT_TIMEOUT, HANG_AFTER, HUNG, TEXT_CACHE, TEXT_RETRY,
    TEXT_TIMEOUT,
};
use super::shared::Shared;
use super::wire::{Desk, FromHelper, Reply, ToHelper, receive, send};

/// Whether the helper lives, shared with the audio thread and the thread that
/// reads from the helper.
#[derive(Clone, Default)]
pub(super) struct Health {
    pub(super) dead: Arc<AtomicBool>,
    reason: Arc<Mutex<Option<String>>>,
}

impl Health {
    fn fail(&self, reason: Option<String>) {
        if let Some(reason) = reason {
            // The first reason stands: killing a hung helper ends it too.
            self.reason
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert(reason);
        }
        self.dead.store(true, Ordering::Release);
    }

    fn is_dead(&self) -> bool {
        self.dead.load(Ordering::Acquire)
    }

    pub(super) fn reason(&self) -> String {
        self.reason
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| ENDED.to_owned())
    }
}

/// The app's end of the control socket.
pub(super) struct Link {
    stream: UnixStream,
    inbox: Receiver<FromHelper>,
    calls: u64,
    changes: Vec<ParamChange>,
    editor_open: bool,
    editor_focused: bool,
    /// What the helper last heard of the app's window and settings.
    desk: Desk,
    /// The last state the helper sent, for a reload after a crash.
    state: Option<Vec<u8>>,
}

impl Drop for Link {
    fn drop(&mut self) {
        // The helper sees the end of the socket and exits.
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}

impl Link {
    /// Starts reading from the helper. The reading thread also waits for the
    /// process to end, and ends it when it does not.
    pub(super) fn start(stream: UnixStream, child: Child, health: Health) -> std::io::Result<Self> {
        let (sender, inbox) = channel();
        let reader = stream.try_clone()?;
        std::thread::Builder::new()
            .name("sandbox control".into())
            .spawn(move || read(reader, child, &sender, &health))?;
        Ok(Self {
            stream,
            inbox,
            calls: 0,
            changes: Vec::new(),
            editor_open: false,
            editor_focused: false,
            desk: Desk::default(),
            state: None,
        })
    }

    pub(super) fn send(&mut self, message: &ToHelper) -> bool {
        send(&mut self.stream, message).is_ok()
    }

    /// The next message, or `None` after `timeout` or when the helper ended.
    pub(super) fn next(&self, timeout: Duration) -> Option<FromHelper> {
        self.inbox.recv_timeout(timeout).ok()
    }

    /// Waits until the reading thread knows how the helper ended.
    pub(super) fn wait_for_end(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
        while !matches!(
            self.inbox.recv_timeout(EXIT_TIMEOUT * 2),
            Err(RecvTimeoutError::Disconnected | RecvTimeoutError::Timeout)
        ) {}
    }

    fn note(&mut self, message: FromHelper) {
        match message {
            FromHelper::Params(changes) => self.changes.extend(changes),
            FromHelper::State(state) => self.state = Some(state),
            FromHelper::Editor { open, focused } => {
                self.editor_open = open;
                self.editor_focused = focused;
            }
            // A late answer to a call given up on. The reading thread takes
            // typed keys out.
            FromHelper::Reply { .. } | FromHelper::Created(_) | FromHelper::Typed(_) => {}
        }
    }

    /// Tells the helper about changes its editor window follows.
    fn send_desk(&mut self) {
        let desk = Desk {
            main: studio_host_common::main_window(),
            piano_keys: studio_host_common::piano_keys(),
        };
        if desk != self.desk {
            self.send(&ToHelper::Desk(desk.clone()));
            self.desk = desk;
        }
    }

    fn pump(&mut self) {
        while let Ok(message) = self.inbox.try_recv() {
            self.note(message);
        }
    }

    /// Sends the message `make` builds and waits for its answer.
    fn call(&mut self, timeout: Duration, make: impl FnOnce(u64) -> ToHelper) -> Option<Reply> {
        self.calls += 1;
        let wanted = self.calls;
        if !self.send(&make(wanted)) {
            return None;
        }
        let deadline = Instant::now() + timeout;
        loop {
            match self.next(deadline.saturating_duration_since(Instant::now()))? {
                FromHelper::Reply { call, reply } if call == wanted => return Some(reply),
                message => self.note(message),
            }
        }
    }
}

fn read(mut stream: UnixStream, mut child: Child, inbox: &Sender<FromHelper>, health: &Health) {
    let mut typing = false;
    while let Ok(message) = receive(&mut stream) {
        // Notes do not wait for the UI thread to look into the inbox.
        if let FromHelper::Typed(key) = message {
            typing = key != TypedKey::ReleaseAll;
            studio_host_common::report_typed(key);
        } else if inbox.send(message).is_err() {
            break;
        }
    }
    if typing {
        studio_host_common::report_typed(TypedKey::ReleaseAll);
    }
    health.fail(None);
    let ended = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if ended.elapsed() < EXIT_TIMEOUT => std::thread::sleep(EXIT_POLL),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                break child.wait().ok();
            }
        }
    };
    health.fail(status.map(|status| format!("{ENDED} ({status})")));
}

pub(super) struct SandboxController {
    link: RefCell<Link>,
    health: Health,
    shared: Arc<Shared>,
    params: Vec<ParamDescriptor>,
    has_editor: bool,
    texts: RefCell<Texts>,
    /// Blocks rendered when last seen to move, and when that was.
    progress: (u64, Instant),
}

/// Value texts by parameter and value bits.
#[derive(Default)]
struct Texts {
    known: HashMap<(ParamId, u64), String>,
    /// No asking before this.
    retry: Option<Instant>,
}

impl SandboxController {
    pub(super) fn new(
        link: Link,
        health: Health,
        shared: Arc<Shared>,
        params: Vec<ParamDescriptor>,
        has_editor: bool,
    ) -> Self {
        Self {
            link: RefCell::new(link),
            health,
            shared,
            params,
            has_editor,
            texts: RefCell::default(),
            progress: (0, Instant::now()),
        }
    }

    fn ask_text(&self, id: ParamId, value: f64) -> Option<String> {
        let mut texts = self.texts.try_borrow_mut().ok()?;
        let key = (id, value.to_bits());
        if let Some(text) = texts.known.get(&key) {
            return Some(text.clone());
        }
        let now = Instant::now();
        if self.health.is_dead() || texts.retry.is_some_and(|retry| now < retry) {
            return None;
        }
        let reply =
            self.link
                .try_borrow_mut()
                .ok()?
                .call(TEXT_TIMEOUT, |call| ToHelper::FormatValue {
                    call,
                    id,
                    value,
                });
        let Some(Reply::Text(text)) = reply else {
            texts.retry = Some(now + TEXT_RETRY);
            return None;
        };
        if texts.known.len() >= TEXT_CACHE {
            texts.known.clear();
        }
        texts.known.insert(key, text.clone());
        Some(text)
    }

    /// Ends a helper that holds a block for too long.
    fn check_progress(&mut self) {
        let replied = self.shared.replied();
        let waiting = self.shared.requested() > replied;
        if !waiting || replied != self.progress.0 {
            self.progress = (replied, Instant::now());
        } else if self.progress.1.elapsed() > HANG_AFTER && !self.health.is_dead() {
            tracing::warn!("a sandboxed plugin hung");
            self.health.fail(Some(HUNG.to_owned()));
            // The reading thread sees the end and kills the process.
            let _ = self.link.get_mut().stream.shutdown(Shutdown::Both);
        }
    }
}

impl Controller for SandboxController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn format_value(&self, id: ParamId, value: f64) -> String {
        self.ask_text(id, value).unwrap_or_else(|| {
            self.params
                .iter()
                .find(|param| param.id == id)
                .map_or_else(|| value.to_string(), |param| param.format(value))
        })
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        let link = self.link.get_mut();
        link.pump();
        if !self.health.is_dead()
            && let Some(Reply::State(Some(state))) =
                link.call(CALL_TIMEOUT, |call| ToHelper::SaveState { call })
        {
            link.state = Some(state);
        }
        link.state.clone().map(StateBlob)
    }

    fn idle(&mut self) {
        self.link.get_mut().pump();
        if self.health.is_dead() {
            let link = self.link.get_mut();
            link.editor_open = false;
            link.editor_focused = false;
        } else {
            let link = self.link.get_mut();
            if link.editor_open {
                link.send_desk();
            }
            self.check_progress();
        }
    }

    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        out.append(&mut self.link.get_mut().changes);
    }

    fn host_param_changed(&mut self, id: ParamId, value: f64) {
        self.link
            .get_mut()
            .send(&ToHelper::ParamChanged { id, value });
    }

    fn has_editor(&self) -> bool {
        self.has_editor && !self.health.is_dead()
    }

    fn open_editor(&mut self, title: &str) -> Result<(), PluginError> {
        if !self.has_editor {
            return Err(PluginError::NoEditor);
        }
        if self.health.is_dead() {
            return Err(PluginError::Editor(self.health.reason()));
        }
        let link = self.link.get_mut();
        link.send_desk();
        let reply = link.call(CALL_TIMEOUT, |call| ToHelper::OpenEditor {
            call,
            title: title.to_owned(),
        });
        match reply {
            Some(Reply::Editor(Ok(()))) => {
                link.editor_open = true;
                Ok(())
            }
            Some(Reply::Editor(Err(reason))) => Err(PluginError::Editor(reason)),
            _ => Err(PluginError::Editor(HUNG.to_owned())),
        }
    }

    fn close_editor(&mut self) {
        let link = self.link.get_mut();
        link.send(&ToHelper::CloseEditor);
        link.editor_open = false;
        link.editor_focused = false;
    }

    fn editor_open(&self) -> bool {
        self.link.try_borrow().is_ok_and(|link| link.editor_open)
    }

    fn editor_focused(&self) -> bool {
        self.link.try_borrow().is_ok_and(|link| link.editor_focused)
    }

    fn sandbox(&self) -> SandboxStatus {
        if self.health.is_dead() {
            SandboxStatus::Crashed {
                reason: self.health.reason(),
            }
        } else {
            SandboxStatus::Running
        }
    }
}

impl Drop for SandboxController {
    fn drop(&mut self) {
        // The processor may outlive this and plays silence.
        self.health.dead.store(true, Ordering::Release);
    }
}
