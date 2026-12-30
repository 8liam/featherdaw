//! The main-thread half of a CLAP instance, and creating instances.

use std::cell::RefCell;
use std::ffi::CString;
use std::io::Cursor;
use std::sync::Arc;
use std::time::Instant;

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, PluginGui};
use clack_extensions::latency::PluginLatency;
use clack_extensions::note_ports::{NoteDialects, NotePortInfoBuffer, PluginNotePorts};
use clack_extensions::params::PluginParams;
use clack_extensions::state::PluginState;
use clack_extensions::timer::PluginTimer;
use clack_host::events::event_types::ParamValueEvent;
use clack_host::prelude::*;
use studio_host_common::config::{
    DEFAULT_EDITOR_SIZE, HOST_NAME, HOST_URL, HOST_VENDOR, HOST_VERSION,
};
use studio_host_common::{ParamReceiver, PluginDescriptor, param_queue};
use studio_plugin::{
    Controller, ParamChange, ParamDescriptor, ParamId, PluginError, ProcessSetup, ProcessorInfo,
    ProcessorInstance, ProcessorState, StateBlob,
};

use crate::ffi;
use crate::host::{ClapHost, MainThread, Shared};
use crate::notes::NoteDialect;
use crate::params;
use crate::processor::{ClapProcessor, Layout};
use crate::shared::Teardown;

/// Extensions the controller uses, looked up once.
#[derive(Clone, Copy)]
struct Extensions {
    params: Option<PluginParams>,
    state: Option<PluginState>,
    gui: Option<PluginGui>,
    timer: Option<PluginTimer>,
}

/// An open editor.
enum Editor {
    /// Embedded in a native window the host owns.
    #[cfg(target_os = "macos")]
    Embedded {
        window: studio_host_common::EditorWindow,
        size: (u32, u32),
    },
    /// A window the plugin owns.
    Floating,
}

/// Main-thread calls, parameter list, state and editor of one instance.
pub(crate) struct ClapController {
    instance: RefCell<Option<PluginInstance<ClapHost>>>,
    teardown: Arc<Teardown>,
    extensions: Extensions,
    params: Vec<ParamDescriptor>,
    receiver: ParamReceiver,
    editor: Option<Editor>,
    has_editor: bool,
    due: Vec<clack_extensions::timer::TimerId>,
}

fn create_error(info: &ProcessorInfo, reason: impl ToString) -> PluginError {
    PluginError::CreateFailed {
        id: info.id.clone(),
        reason: reason.to_string(),
    }
}

/// Loads the plugin, restores `state`, activates it for `setup` and splits
/// it into a processor and a controller.
pub(crate) fn instantiate(
    descriptor: &PluginDescriptor,
    info: &ProcessorInfo,
    state: &ProcessorState,
    setup: &ProcessSetup,
) -> Result<ProcessorInstance, PluginError> {
    let entry = ffi::load_entry(&descriptor.path).map_err(|e| create_error(info, e))?;
    let host_info = HostInfo::new(HOST_NAME, HOST_VENDOR, HOST_URL, HOST_VERSION)
        .map_err(|e| create_error(info, e))?;
    let plugin_id =
        CString::new(descriptor.format_id.as_str()).map_err(|e| create_error(info, e))?;
    let mut instance = PluginInstance::<ClapHost>::new(
        |_| Shared::default(),
        |shared| MainThread::new(shared),
        &entry,
        &plugin_id,
        &host_info,
    )
    .map_err(|e| create_error(info, e))?;

    let handle = instance.plugin_handle();
    let extensions = Extensions {
        params: handle.get_extension(),
        state: handle.get_extension(),
        gui: handle.get_extension(),
        timer: handle.get_extension(),
    };
    if !state.blob.is_empty() {
        let saved = extensions.state.ok_or_else(|| PluginError::InvalidState {
            id: info.id.clone(),
            reason: "the plugin cannot load saved state".into(),
        })?;
        saved
            .load(&handle, &mut Cursor::new(&state.blob.0))
            .map_err(|e| PluginError::InvalidState {
                id: info.id.clone(),
                reason: e.to_string(),
            })?;
    }
    let params = extensions
        .params
        .map(|ext| params::descriptors(&ext, &handle))
        .unwrap_or_default();
    let layout_ports = ports(&handle, setup);
    let has_editor = extensions
        .gui
        .is_some_and(|gui| editor_api(&gui, &handle).is_some());

    // Saved values go in before activation and again with the first block.
    let initial: Vec<(ParamId, f64)> = state
        .params
        .iter()
        .filter(|value| params.iter().any(|param| param.id == value.id))
        .map(|value| (value.id, value.value))
        .collect();
    if let (Some(ext), Some(mut inactive)) = (extensions.params, instance.inactive_plugin_handle())
    {
        let mut events = EventBuffer::with_capacity(initial.len());
        for &(id, value) in &initial {
            events.push(&ParamValueEvent::new(
                0,
                ClapId::new(id.0),
                Pckn::match_all(),
                value,
            ));
        }
        let mut out = EventBuffer::new();
        ext.flush(&mut inactive, &events.as_input(), &mut out.as_output());
    }

    let max_frames = u32::try_from(setup.max_block_frames).unwrap_or(u32::MAX);
    let audio = instance
        .activate(
            |_, _| (),
            PluginAudioConfiguration {
                sample_rate: f64::from(setup.sample_rate),
                min_frames_count: 1,
                max_frames_count: max_frames,
            },
        )
        .map_err(|e| create_error(info, e))?;
    let handle = instance.plugin_handle();
    let latency = handle
        .get_extension::<PluginLatency>()
        .map_or(0, |ext| ext.get(&handle));
    let layout = Layout {
        latency,
        ..layout_ports
    };

    let teardown = Arc::new(Teardown::default());
    let (sender, receiver) = param_queue();
    let processor = ClapProcessor::new(audio, Arc::clone(&teardown), layout, initial, sender);
    let controller = ClapController {
        instance: RefCell::new(Some(instance)),
        teardown,
        extensions,
        params,
        receiver,
        editor: None,
        has_editor,
        due: Vec::new(),
    };
    Ok(ProcessorInstance {
        processor: Box::new(processor),
        controller: Box::new(controller),
    })
}

/// Audio port channel counts and the note dialect of an inactive plugin.
fn ports(handle: &PluginMainThreadHandle, setup: &ProcessSetup) -> Layout {
    let mut buffer = AudioPortInfoBuffer::new();
    let channels = |ext: &PluginAudioPorts, input: bool, buffer: &mut AudioPortInfoBuffer| {
        (0..ext.count(handle, input))
            .map(|index| {
                ext.get(handle, index, input, buffer)
                    .map_or(0, |info| info.channel_count)
            })
            .collect::<Vec<u32>>()
    };
    let (inputs, outputs) = match handle.get_extension::<PluginAudioPorts>() {
        Some(ext) => (
            channels(&ext, true, &mut buffer),
            channels(&ext, false, &mut buffer),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let notes = handle
        .get_extension::<PluginNotePorts>()
        .filter(|ext| ext.count(handle, true) > 0)
        .and_then(|ext| {
            let mut buffer = NotePortInfoBuffer::new();
            let info = ext.get(handle, 0, true, &mut buffer)?;
            let dialects = info.supported_dialects;
            Some(if dialects.contains(NoteDialects::CLAP) {
                NoteDialect::Clap
            } else if dialects.contains(NoteDialects::MIDI) {
                NoteDialect::Midi
            } else {
                NoteDialect::None
            })
        })
        .unwrap_or(NoteDialect::None);
    Layout {
        inputs,
        outputs,
        notes,
        latency: 0,
        setup: *setup,
    }
}

/// The editor configuration this host can use with the plugin, embedded
/// first.
fn editor_api(
    gui: &PluginGui,
    handle: &PluginMainThreadHandle,
) -> Option<GuiConfiguration<'static>> {
    let embedded = GuiConfiguration {
        api_type: GuiApiType::COCOA,
        is_floating: false,
    };
    if studio_host_common::EMBEDDING_SUPPORTED && gui.is_api_supported(handle, embedded) {
        return Some(embedded);
    }
    let floating = GuiConfiguration {
        api_type: GuiApiType::default_for_current_platform()?,
        is_floating: true,
    };
    gui.is_api_supported(handle, floating).then_some(floating)
}

impl ClapController {
    fn with_handle<R>(&self, f: impl FnOnce(&mut PluginInstance<ClapHost>) -> R) -> Option<R> {
        let mut instance = self.instance.try_borrow_mut().ok()?;
        instance.as_mut().map(f)
    }

    fn open(&mut self, title: &str) -> Result<Editor, String> {
        let gui = self.extensions.gui.ok_or("no GUI")?;
        self.with_handle(|instance| {
            let handle = instance.plugin_handle();
            let config = editor_api(&gui, &handle).ok_or("no supported GUI API")?;
            gui.create(&handle, config).map_err(|e| e.to_string())?;
            if config.is_floating {
                if let Ok(title) = CString::new(title) {
                    gui.suggest_title(&handle, &title);
                }
                gui.show(&handle).map_err(|e| e.to_string())?;
                return Ok(Editor::Floating);
            }
            Self::embed(&gui, &handle, title)
        })
        .ok_or_else(|| "the plugin is busy".to_owned())?
    }

    #[cfg(target_os = "macos")]
    fn embed(
        gui: &PluginGui,
        handle: &PluginMainThreadHandle,
        title: &str,
    ) -> Result<Editor, String> {
        let size = gui
            .get_size(handle)
            .map_or(DEFAULT_EDITOR_SIZE, |size| (size.width, size.height));
        let Some(window) = studio_host_common::EditorWindow::open(title, size.0, size.1) else {
            gui.destroy(handle);
            return Err("editors open on the main thread only".into());
        };
        window.set_resizable(gui.can_resize(handle));
        if let Err(error) = ffi::set_parent_cocoa(gui, handle, window.view_ptr()) {
            gui.destroy(handle);
            return Err(error);
        }
        let _ = gui.show(handle);
        Ok(Editor::Embedded { window, size })
    }

    #[cfg(not(target_os = "macos"))]
    fn embed(
        gui: &PluginGui,
        handle: &PluginMainThreadHandle,
        _title: &str,
    ) -> Result<Editor, String> {
        let _ = DEFAULT_EDITOR_SIZE;
        gui.destroy(handle);
        Err("embedded editors are not supported on this platform".into())
    }

    fn idle_editor(&mut self) {
        #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
        let Some(gui) = self.extensions.gui else {
            return;
        };
        let closed = self
            .with_handle(|instance| instance.access_shared_handler(Shared::take_gui_closed))
            .unwrap_or(false);
        match self.editor.as_mut() {
            Some(Editor::Floating) if closed => self.close_editor(),
            None | Some(Editor::Floating) => {}
            #[cfg(target_os = "macos")]
            Some(Editor::Embedded { window, size }) => {
                if window.is_closed() {
                    self.close_editor();
                    return;
                }
                let requested = self.instance.try_borrow_mut().ok().and_then(|instance| {
                    instance
                        .as_ref()
                        .and_then(|i| i.access_shared_handler(Shared::take_resize))
                });
                let mut instance = self.instance.borrow_mut();
                let Some(instance) = instance.as_mut() else {
                    return;
                };
                let handle = instance.plugin_handle();
                if let Some(new) = requested {
                    window.set_size(new.width, new.height);
                    *size = (new.width, new.height);
                    let _ = gui.set_size(&handle, new);
                } else if window.size() != *size {
                    let (width, height) = window.size();
                    let wanted = clack_extensions::gui::GuiSize { width, height };
                    let adjusted = gui.adjust_size(&handle, wanted).unwrap_or(wanted);
                    if gui.set_size(&handle, adjusted).is_ok() {
                        window.set_size(adjusted.width, adjusted.height);
                        *size = (adjusted.width, adjusted.height);
                    }
                }
            }
        }
    }
}

impl Controller for ClapController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn format_value(&self, id: ParamId, value: f64) -> String {
        let fallback = || {
            self.params
                .iter()
                .find(|param| param.id == id)
                .map_or_else(|| value.to_string(), |param| param.format(value))
        };
        let Some(ext) = self.extensions.params else {
            return fallback();
        };
        self.with_handle(|instance| {
            params::value_text(&ext, &instance.plugin_handle(), ClapId::new(id.0), value)
        })
        .unwrap_or_else(fallback)
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        let Some(ext) = self.extensions.state else {
            return Some(StateBlob::default());
        };
        self.with_handle(|instance| {
            let mut data = Vec::new();
            match ext.save(&instance.plugin_handle(), &mut data) {
                Ok(()) => Some(StateBlob(data)),
                Err(error) => {
                    tracing::warn!(%error, "a CLAP plugin did not save its state");
                    None
                }
            }
        })
        .flatten()
    }

    fn idle(&mut self) {
        let timer = self.extensions.timer;
        let mut due = std::mem::take(&mut self.due);
        self.with_handle(|instance| {
            if instance.access_shared_handler(Shared::take_callback) {
                instance.call_on_main_thread_callback();
            }
            let dropped = instance.access_shared_handler(Shared::take_dropped_logs);
            if dropped > 0 {
                tracing::debug!(
                    dropped,
                    "CLAP plugin log messages from the audio thread dropped"
                );
            }
            if instance.access_shared_handler(Shared::take_restart) {
                tracing::info!("a CLAP plugin asked for a restart, which is not supported yet");
            }
            if let Some(timer) = timer {
                instance.access_handler(|host| host.due_timers(Instant::now(), &mut due));
                let handle = instance.plugin_handle();
                for id in due.drain(..) {
                    timer.on_timer(&handle, id);
                }
            }
        });
        self.due = due;
        self.idle_editor();
    }

    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        self.receiver.drain_into(out);
    }

    fn has_editor(&self) -> bool {
        self.has_editor
    }

    fn open_editor(&mut self, title: &str) -> Result<(), PluginError> {
        match &self.editor {
            #[cfg(target_os = "macos")]
            Some(Editor::Embedded { window, .. }) => {
                window.focus();
                return Ok(());
            }
            Some(Editor::Floating) => {
                if let Some(gui) = self.extensions.gui {
                    self.with_handle(|instance| gui.show(&instance.plugin_handle()));
                }
                return Ok(());
            }
            None => {}
        }
        let editor = self.open(title).map_err(PluginError::Editor)?;
        self.editor = Some(editor);
        Ok(())
    }

    fn close_editor(&mut self) {
        let Some(_editor) = self.editor.take() else {
            return;
        };
        if let Some(gui) = self.extensions.gui {
            self.with_handle(|instance| gui.destroy(&instance.plugin_handle()));
        }
        // `_editor` drops here: the plugin view is gone, so the window can
        // close now.
    }

    fn editor_open(&self) -> bool {
        self.editor.is_some()
    }

    fn editor_focused(&self) -> bool {
        match &self.editor {
            #[cfg(target_os = "macos")]
            Some(Editor::Embedded { window, .. }) => window.is_focused(),
            Some(Editor::Floating) | None => false,
        }
    }
}

impl Drop for ClapController {
    fn drop(&mut self) {
        self.close_editor();
        if let Some(instance) = self.instance.get_mut().take() {
            self.teardown.instance_dropped(instance);
        }
    }
}
