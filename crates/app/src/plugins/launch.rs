//! Launch hook: `FEATHERDAW_OPEN_PLUGIN=<processor id>` adds that plugin
//! once it is registered and opens its editor: the plugin's own window, or
//! the parameter editor dialog for a plugin without one. For demos and
//! screenshots.

use gpui::{App, Context};
use studio_core::{Channel, Edit, EffectSlot, MixerTrackIndex, ProcessorKey};
use studio_panels::ParamEditor;
use studio_plugin::{PluginError, ProcessorConfig, ProcessorId, ProcessorKind};
use studio_state::AppState;

use super::config::{OPEN_PLUGIN_CHANNEL, OPEN_PLUGIN_ENV};
use super::types::{LaunchHook, PluginLibrary};

/// Insert that gets a hook effect.
const HOOK_TRACK: MixerTrackIndex = MixerTrackIndex(1);

/// The hook from the environment, if set.
pub(super) fn from_env() -> Option<LaunchHook> {
    let id = std::env::var(OPEN_PLUGIN_ENV).ok()?;
    Some(LaunchHook::Waiting(ProcessorId::new(id)))
}

fn add(id: &ProcessorId, cx: &mut App) -> Option<(ProcessorKey, String)> {
    let app = AppState::global(cx);
    let info = app
        .engine
        .read(cx)
        .processors()
        .registry()
        .get(id)?
        .info()
        .clone();
    let project = app.project.clone();
    let result = project.update(cx, |store, cx| {
        let config = ProcessorConfig::new(id.clone());
        match info.kind {
            ProcessorKind::Instrument => {
                let channel = store.allocate_channel_id();
                let index = store.project().channels.len();
                let edit = Edit::AddChannel {
                    channel: Channel::instrument(channel, OPEN_PLUGIN_CHANNEL, config),
                    index,
                };
                store
                    .apply(edit, cx)
                    .map(|()| ProcessorKey::Channel(channel))
            }
            ProcessorKind::Effect => {
                let slot = store.allocate_effect_slot_id();
                let edit = Edit::AddEffect {
                    track: HOOK_TRACK,
                    slot: EffectSlot::new(slot, config),
                    index: 0,
                };
                store.apply(edit, cx).map(|()| ProcessorKey::Effect(slot))
            }
        }
    });
    match result {
        Ok(key) => Some((key, info.name)),
        Err(error) => {
            tracing::warn!(%error, "launch hook could not add the plugin");
            None
        }
    }
}

impl PluginLibrary {
    /// Advances the hook: adds the plugin once registered, then opens its
    /// editor once the instance exists.
    pub(super) fn run_hook(&mut self, cx: &mut Context<Self>) {
        let next = match self.hook.take() {
            Some(LaunchHook::Waiting(id)) => match add(&id, cx) {
                Some((key, name)) => Some(LaunchHook::Added(key, name)),
                None => Some(LaunchHook::Waiting(id)),
            },
            Some(LaunchHook::Added(key, name)) => {
                let engine = AppState::global(cx).engine.clone();
                let opened = engine.update(cx, |bridge, _| {
                    bridge
                        .processors_mut()
                        .controller_mut(key)
                        .map(|controller| controller.open_editor(&name))
                });
                match opened {
                    None => Some(LaunchHook::Added(key, name)),
                    Some(Err(PluginError::NoEditor)) => {
                        open_dialog(key, name, cx);
                        None
                    }
                    Some(result) => {
                        if let Err(error) = result {
                            tracing::warn!(%error, "launch hook could not open the editor");
                        }
                        None
                    }
                }
            }
            None => None,
        };
        self.hook = next;
    }
}

/// Opens the parameter editor dialog of `key` in the first app window.
fn open_dialog(key: ProcessorKey, name: String, cx: &mut App) {
    let Some(window) = cx.windows().first().copied() else {
        tracing::warn!("launch hook found no window for the editor");
        return;
    };
    let opened = window.update(cx, |_, window, cx| ParamEditor::open(key, name, window, cx));
    if let Err(error) = opened {
        tracing::warn!(%error, "launch hook could not open the editor");
    }
}
