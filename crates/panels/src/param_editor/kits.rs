//! Drum Pads row: load a sample per pad from a file picker or a browser drop.
//! The file picker and channel lookup also serve the Loop Slicer's rows.

use std::path::PathBuf;
use studio_ui::TooltipExt as _;

use gpui::component::Sizable as _;
use gpui::component::button::Button;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, SharedString, Styled as _, Window, div,
};
use studio_core::{ChannelId, ProcessorKey};
use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{PAD_COUNT, PADS_ID, PadKit};
use studio_state::{AppState, DraggedSample};

use super::config::*;
use super::types::ParamEditor;
use crate::presets;

impl ParamEditor {
    /// One button per Drum Pads pad with its sample name. Clicking picks a
    /// file; a sample dropped on a pad loads there.
    pub(super) fn pads_row(
        &self,
        config: &ProcessorConfig,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if config.processor.as_str() != PADS_ID {
            return None;
        }
        let key = self.key;
        let kit = PadKit::from_blob(&config.state.blob).unwrap_or_default();
        let cells = (0..PAD_COUNT).map(|pad| {
            let name = kit.pad_name(pad).unwrap_or_else(|| EMPTY_PAD.to_owned());
            div()
                .id((PAD_CELL_ID, pad))
                .on_drop(cx.listener(move |_, sample: &DraggedSample, _, cx| {
                    load_pad(key, pad, sample.path.clone(), cx);
                    cx.stop_propagation();
                }))
                .child(
                    Button::new((PAD_BUTTON_ID, pad))
                        .small()
                        .label(SharedString::from(format!("{} {name}", pad + 1)))
                        .tip(PAD_TOOLTIP)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.pick_file(LOAD_PAD, window, cx, move |path, cx| {
                                load_pad(key, pad, path, cx);
                            });
                        })),
                )
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(cells)
                .into_any_element(),
        )
    }

    /// Opens a file picker and hands the chosen file to `picked`.
    pub(super) fn pick_file(
        &mut self,
        prompt: &'static str,
        _: &mut Window,
        cx: &mut Context<Self>,
        picked: impl FnOnce(PathBuf, &mut App) + 'static,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let result = paths.await;
            let _ = this.update(cx, |_, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        picked(path, cx);
                    }
                }
                Ok(Err(error)) => hint(error.to_string(), cx),
                _ => {}
            });
        })
        .detach();
    }
}

/// The channel a key names; kits play on instrument channels only.
pub(super) fn channel(key: ProcessorKey, cx: &mut App) -> Option<ChannelId> {
    match key {
        ProcessorKey::Channel(channel) => Some(channel),
        ProcessorKey::Effect(_) => {
            hint(NOT_A_CHANNEL.to_owned(), cx);
            None
        }
    }
}

fn load_pad(key: ProcessorKey, pad: usize, path: PathBuf, cx: &mut App) {
    if let Some(channel) = channel(key, cx) {
        presets::load_pad(channel, pad, &path, cx);
    }
}

pub(super) fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}
