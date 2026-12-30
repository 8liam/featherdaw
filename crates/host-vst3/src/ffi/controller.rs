//! The UI-thread half of a VST3 instance.

use std::sync::Arc;

use studio_host_common::ParamReceiver;
use studio_plugin::{Controller, ParamChange, ParamDescriptor, ParamId, PluginError, StateBlob};
use vst3::Steinberg::Vst::IEditControllerTrait;

use super::plugin::Plugin;
use crate::params::to_normalized;

/// Parameters, state and editor of one VST3 instance.
pub(crate) struct Vst3Controller {
    /// Dropped first: the view is removed before the plugin can shut down.
    #[cfg(target_os = "macos")]
    editor: Option<editor::Editor>,
    plugin: Arc<Plugin>,
    params: Vec<ParamDescriptor>,
    receiver: ParamReceiver,
    /// Checked once: asking means creating a whole view.
    has_editor: bool,
}

impl Vst3Controller {
    pub(crate) fn new(
        plugin: Arc<Plugin>,
        params: Vec<ParamDescriptor>,
        receiver: ParamReceiver,
    ) -> Self {
        #[cfg(target_os = "macos")]
        let has_editor = editor::supported(&plugin);
        #[cfg(not(target_os = "macos"))]
        let has_editor = false;
        Self {
            #[cfg(target_os = "macos")]
            editor: None,
            plugin,
            params,
            receiver,
            has_editor,
        }
    }

    fn steps(&self, id: ParamId) -> Option<i32> {
        self.params
            .iter()
            .find(|param| param.id == id)
            .map(|param| param.max as i32 * i32::from(param.is_discrete()))
    }
}

impl Controller for Vst3Controller {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn format_value(&self, id: ParamId, value: f64) -> String {
        self.steps(id)
            .and_then(|steps| self.plugin.value_text(id.0, to_normalized(steps, value)))
            .unwrap_or_else(|| format!("{value:.2}"))
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        let blob = self.plugin.save().map(StateBlob);
        if blob.is_none() {
            tracing::warn!("a VST3 plugin did not save its state");
        }
        blob
    }

    fn idle(&mut self) {
        #[cfg(target_os = "macos")]
        if let Some(editor) = &mut self.editor
            && !editor.idle(&self.plugin)
        {
            self.editor = None;
        }
    }

    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        self.receiver.drain_into(out);
    }

    fn host_param_changed(&mut self, id: ParamId, value: f64) {
        if let Some(steps) = self.steps(id) {
            // SAFETY: a UI-thread call on the live controller.
            unsafe {
                self.plugin
                    .controller
                    .setParamNormalized(id.0, to_normalized(steps, value));
            }
        }
    }

    fn has_editor(&self) -> bool {
        self.has_editor
    }

    fn open_editor(&mut self, title: &str) -> Result<(), PluginError> {
        #[cfg(target_os = "macos")]
        {
            if let Some(editor) = &self.editor {
                editor.focus();
                return Ok(());
            }
            self.editor = Some(editor::Editor::open(&self.plugin, title)?);
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = title;
            Err(PluginError::NoEditor)
        }
    }

    fn close_editor(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.editor = None;
        }
    }

    fn editor_open(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.editor.is_some()
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    #[cfg(target_os = "macos")]
    fn editor_focused(&self) -> bool {
        self.editor.as_ref().is_some_and(editor::Editor::is_focused)
    }
}

#[cfg(target_os = "macos")]
mod editor {
    use studio_host_common::EditorWindow;
    use studio_plugin::PluginError;
    use vst3::ComPtr;
    use vst3::Steinberg::Vst::IEditControllerTrait;
    use vst3::Steinberg::{IPlugFrame, IPlugView, IPlugViewTrait, ViewRect, kResultTrue};

    use super::super::host::raw;
    use super::super::plugin::Plugin;
    use crate::config::{EDITOR_VIEW, PLATFORM_NSVIEW};

    /// An editor view inside a host window.
    pub(super) struct Editor {
        view: ComPtr<IPlugView>,
        window: EditorWindow,
        size: (u32, u32),
    }

    fn create_view(plugin: &Plugin) -> Option<ComPtr<IPlugView>> {
        // SAFETY: a UI-thread call; the view comes back owned.
        let view = unsafe { ComPtr::from_raw(plugin.controller.createView(EDITOR_VIEW.as_ptr())) }?;
        // SAFETY: a query on the live view.
        let ok = unsafe { view.isPlatformTypeSupported(PLATFORM_NSVIEW.as_ptr()) } == kResultTrue;
        ok.then_some(view)
    }

    /// Whether the plugin has an NSView editor.
    pub(super) fn supported(plugin: &Plugin) -> bool {
        create_view(plugin).is_some()
    }

    fn rect_size(rect: &ViewRect) -> (u32, u32) {
        (
            u32::try_from(rect.right - rect.left).unwrap_or(0).max(1),
            u32::try_from(rect.bottom - rect.top).unwrap_or(0).max(1),
        )
    }

    impl Editor {
        pub(super) fn open(plugin: &Plugin, title: &str) -> Result<Self, PluginError> {
            let view = create_view(plugin).ok_or(PluginError::NoEditor)?;
            // SAFETY: UI-thread view calls with live pointers.
            unsafe {
                let mut rect: ViewRect = std::mem::zeroed();
                view.getSize(&mut rect);
                let size = rect_size(&rect);
                let window = EditorWindow::open(title, size.0, size.1).ok_or_else(|| {
                    PluginError::Editor("editors open on the main thread only".into())
                })?;
                view.setFrame(raw::<_, IPlugFrame>(&plugin.frame));
                if view.attached(window.view_ptr(), PLATFORM_NSVIEW.as_ptr())
                    != vst3::Steinberg::kResultOk
                {
                    view.setFrame(std::ptr::null_mut());
                    return Err(PluginError::Editor("the plugin view did not attach".into()));
                }
                window.set_resizable(view.canResize() == kResultTrue);
                Ok(Self { view, window, size })
            }
        }

        pub(super) fn focus(&self) {
            self.window.focus();
        }

        pub(super) fn is_focused(&self) -> bool {
            self.window.is_focused()
        }

        /// Follows resize requests and the window. False once the window
        /// was closed.
        pub(super) fn idle(&mut self, plugin: &Plugin) -> bool {
            if self.window.is_closed() {
                return false;
            }
            if let Some(size) = plugin.frame.take_request() {
                self.resize(size);
            } else {
                let size = self.window.size();
                if size != self.size {
                    self.size = size;
                    let mut rect = ViewRect {
                        left: 0,
                        top: 0,
                        right: i32::try_from(size.0).unwrap_or(i32::MAX),
                        bottom: i32::try_from(size.1).unwrap_or(i32::MAX),
                    };
                    // SAFETY: a UI-thread call with a live rect.
                    unsafe { self.view.onSize(&mut rect) };
                }
            }
            true
        }

        fn resize(&mut self, size: (u32, u32)) {
            self.size = size;
            self.window.set_size(size.0, size.1);
            let mut rect = ViewRect {
                left: 0,
                top: 0,
                right: i32::try_from(size.0).unwrap_or(i32::MAX),
                bottom: i32::try_from(size.1).unwrap_or(i32::MAX),
            };
            // SAFETY: a UI-thread call with a live rect.
            unsafe { self.view.onSize(&mut rect) };
        }
    }

    impl Drop for Editor {
        fn drop(&mut self) {
            // SAFETY: detaching a live view before the window closes.
            unsafe {
                self.view.removed();
                self.view.setFrame(std::ptr::null_mut());
            }
        }
    }
}
