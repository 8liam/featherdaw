//! The main-thread half of an Audio Unit instance.

use std::sync::Arc;

use studio_host_common::{EditorWindow, ParamReceiver};
use studio_plugin::{Controller, ParamChange, ParamDescriptor, ParamId, PluginError, StateBlob};

use super::ffi::{Listener, Unit, View};

/// Parameters, state and editor of one Audio Unit.
pub(crate) struct AuController {
    /// Dropped first: the view leaves the window, then the window closes.
    editor: Option<(View, EditorWindow)>,
    listener: Option<Listener>,
    unit: Arc<Unit>,
    params: Vec<ParamDescriptor>,
    receiver: ParamReceiver,
}

impl AuController {
    pub(crate) fn new(
        unit: Arc<Unit>,
        params: Vec<ParamDescriptor>,
        listener: Option<Listener>,
        receiver: ParamReceiver,
    ) -> Self {
        Self {
            editor: None,
            listener,
            unit,
            params,
            receiver,
        }
    }
}

impl Controller for AuController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        let blob = self.unit.class_info().map(StateBlob);
        if blob.is_none() {
            tracing::warn!("an Audio Unit did not save its state");
        }
        blob
    }

    fn idle(&mut self) {
        if self
            .editor
            .as_ref()
            .is_some_and(|(_, window)| window.is_closed())
        {
            self.close_editor();
        }
    }

    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        self.receiver.drain_into(out);
    }

    fn host_param_changed(&mut self, id: ParamId, value: f64) {
        if self.editor.is_some() {
            self.unit
                .notify_parameter(self.listener.as_ref(), id.0, value as f32);
        }
    }

    fn has_editor(&self) -> bool {
        true
    }

    fn open_editor(&mut self, title: &str) -> Result<(), PluginError> {
        if let Some((_, window)) = &self.editor {
            window.focus();
            return Ok(());
        }
        let view = self
            .unit
            .editor_view()
            .ok_or_else(|| PluginError::Editor("the Audio Unit has no view".into()))?;
        let (width, height) = view.size();
        let window = EditorWindow::open(title, width, height)
            .ok_or_else(|| PluginError::Editor("editors open on the main thread only".into()))?;
        if !view.attach(window.view_ptr()) {
            return Err(PluginError::Editor("the editor window has no view".into()));
        }
        self.editor = Some((view, window));
        Ok(())
    }

    fn close_editor(&mut self) {
        self.editor = None;
    }

    fn editor_open(&self) -> bool {
        self.editor.is_some()
    }

    fn editor_focused(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|(_, window)| window.is_focused())
    }
}
