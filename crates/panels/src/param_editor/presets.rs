//! The preset bar: menu, arrows, save and load, and the file row of the
//! Sampler and of Prism.

use std::path::{Path, PathBuf};

use gpui::component::Sizable as _;
use gpui::component::button::Button;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, SharedString, Styled as _, Window, div, px,
};
use studio_core::ProcessorKey;
use studio_library::presets as preset_paths;
use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{
    ATLAS_BUILTIN_PATCHES, ATLAS_ID, ATLAS_PATCH_EXTENSIONS, AtlasPatch, AtlasState, PRISM_ID,
    SAMPLER_ID, sample_name, wavetable_name,
};
use studio_project::{list_presets, load_preset};
use studio_state::{AppState, DraggedSample};
use studio_ui::ThemeColors;

use super::config::*;
use super::types::ParamEditor;
use crate::presets::{self, LoadedPreset};

impl ParamEditor {
    /// The arrows, the preset menu and the save and load buttons.
    pub(super) fn preset_bar(
        &self,
        config: &ProcessorConfig,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let this = cx.entity().downgrade();
        let processor = config.processor.clone();
        let current = self.current.as_ref().map(|loaded| loaded.path.clone());
        let label = match &self.current {
            Some(loaded) if loaded.config.state != config.state => {
                format!("{}{MODIFIED_MARK}", loaded.name)
            }
            Some(loaded) => loaded.name.clone(),
            None => PRESETS_LABEL.to_owned(),
        };
        let menu = Button::new(PRESET_MENU)
            .small()
            .w(px(PRESET_MENU_WIDTH))
            .label(label)
            .tooltip(MENU_TOOLTIP)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let entries = list_presets(&processor);
                if entries.is_empty() {
                    return menu.label(NO_PRESETS);
                }
                let mut menu = menu.scrollable(true).max_h(px(PRESET_MENU_HEIGHT));
                let mut previous = None;
                for entry in entries {
                    if previous.is_some_and(|source| source != entry.source) {
                        menu = menu.separator();
                    }
                    previous = Some(entry.source);
                    let (this, path) = (this.clone(), entry.path.clone());
                    menu = menu.item(
                        PopupMenuItem::new(entry.name)
                            .checked(current.as_deref() == Some(entry.path.as_path()))
                            .on_click(move |_, _, cx| {
                                let path = path.clone();
                                this.update(cx, |editor, cx| editor.load_file(&path, cx))
                                    .ok();
                            }),
                    );
                }
                menu
            });
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("preset-previous")
                    .small()
                    .label(PREVIOUS)
                    .tooltip(PREVIOUS_TOOLTIP)
                    .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx))),
            )
            .child(menu)
            .child(
                Button::new("preset-next")
                    .small()
                    .label(NEXT)
                    .tooltip(NEXT_TOOLTIP)
                    .on_click(cx.listener(|this, _, _, cx| this.step(1, cx))),
            )
            .child(
                Button::new("preset-save")
                    .small()
                    .label(SAVE)
                    .tooltip(SAVE_TOOLTIP)
                    .on_click(cx.listener(|this, _, window, cx| this.pick_save_path(window, cx))),
            )
            .child(
                Button::new("preset-load")
                    .small()
                    .label(LOAD)
                    .tooltip(LOAD_TOOLTIP)
                    .on_click(cx.listener(|this, _, window, cx| this.pick_preset_file(window, cx))),
            )
            .into_any_element()
    }

    /// The Sampler's sample or Prism's imported wavetable, with a load
    /// button, or nothing for other processors. A sample dragged from the
    /// browser onto the row loads too.
    pub(super) fn sampler_row(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (label, tooltip, name) = match config.processor.as_str() {
            SAMPLER_ID => (
                LOAD_SAMPLE,
                LOAD_SAMPLE_TOOLTIP,
                sample_name(&config.state.blob),
            ),
            PRISM_ID => (
                LOAD_WAVETABLE,
                LOAD_WAVETABLE_TOOLTIP,
                wavetable_name(&config.state.blob),
            ),
            _ => return None,
        };
        let key = self.key;
        Some(
            div()
                .id(SAMPLE_NAME_ID)
                .flex()
                .items_center()
                .gap_2()
                .on_drop(cx.listener(move |_, sample: &DraggedSample, _, cx| {
                    load_sample(key, &sample.path, cx);
                    cx.stop_propagation();
                }))
                .child(
                    Button::new("sampler-load")
                        .small()
                        .label(label)
                        .tooltip(tooltip)
                        .on_click(cx.listener(|this, _, window, cx| this.pick_sample(window, cx))),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(colors.text_muted)
                        .child(SharedString::from(name)),
                )
                .into_any_element(),
        )
    }

    /// One patch menu per Atlas layer, or nothing for other processors.
    pub(super) fn atlas_rows(
        &self,
        config: &ProcessorConfig,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if config.processor.as_str() != ATLAS_ID {
            return None;
        }
        let state = AtlasState::from_blob(&config.state.blob).unwrap_or_default();
        let key = self.key;
        let this = cx.entity().downgrade();
        let rows = state
            .layers
            .into_iter()
            .enumerate()
            .map(|(index, current)| {
                let label = current
                    .as_ref()
                    .map_or_else(|| ATLAS_EMPTY.to_owned(), AtlasPatch::label);
                let this = this.clone();
                Button::new((ATLAS_LAYER_ID, index))
                    .small()
                    .w(px(ATLAS_MENU_WIDTH))
                    .label(atlas_layer_label(index, &label))
                    .tooltip(ATLAS_LAYER_TOOLTIP)
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        for name in ATLAS_BUILTIN_PATCHES {
                            let patch = AtlasPatch::Builtin {
                                name: name.to_owned(),
                            };
                            menu = menu.item(
                                PopupMenuItem::new(name)
                                    .checked(current.as_ref() == Some(&patch))
                                    .on_click(move |_, _, cx| {
                                        load_atlas(key, index, Some(patch.clone()), cx);
                                    }),
                            );
                        }
                        menu = menu.separator();
                        if let Some(AtlasPatch::File { path, preset }) = &current
                            && current.as_ref().is_some_and(AtlasPatch::is_sf2)
                        {
                            for (text, step) in
                                [(ATLAS_NEXT_PRESET, 1), (ATLAS_PREVIOUS_PRESET, -1)]
                            {
                                let Some(preset) = preset.checked_add_signed(step) else {
                                    continue;
                                };
                                let patch = AtlasPatch::File {
                                    path: path.clone(),
                                    preset,
                                };
                                menu = menu.item(PopupMenuItem::new(text).on_click(
                                    move |_, _, cx| load_atlas(key, index, Some(patch.clone()), cx),
                                ));
                            }
                        }
                        let this = this.clone();
                        menu.item(PopupMenuItem::new(ATLAS_LOAD_FILE).on_click(
                            move |_, window, cx| {
                                this.update(cx, |editor, cx| editor.pick_patch(index, window, cx))
                                    .ok();
                            },
                        ))
                        .item(
                            PopupMenuItem::new(ATLAS_CLEAR)
                                .on_click(move |_, _, cx| load_atlas(key, index, None, cx)),
                        )
                    })
            });
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .children(rows)
                .into_any_element(),
        )
    }

    fn pick_patch(&mut self, layer: usize, _: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(ATLAS_PICK_PROMPT.into()),
        });
        let key = self.key;
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |_, cx| match result {
                Ok(Ok(Some(paths))) => {
                    let Some(path) = paths.first() else { return };
                    let known = path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| {
                            ATLAS_PATCH_EXTENSIONS
                                .iter()
                                .any(|name| name.eq_ignore_ascii_case(ext))
                        });
                    if !known {
                        hint(ATLAS_NOT_PATCH.to_owned(), cx);
                        return;
                    }
                    let patch = AtlasPatch::File {
                        path: path.clone(),
                        preset: 0,
                    };
                    load_atlas(key, layer, Some(patch), cx);
                }
                Ok(Err(error)) => hint(error.to_string(), cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Loads a preset file into this editor's processor.
    pub(super) fn load_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        let result = load_preset(path)
            .map_err(|error| error.to_string())
            .and_then(|preset| {
                presets::apply_to(self.key, &preset, cx)?;
                Ok(LoadedPreset {
                    name: preset.name,
                    path: path.to_path_buf(),
                    config: preset.config,
                })
            });
        match result {
            Ok(loaded) => self.current = Some(loaded),
            Err(error) => hint(error, cx),
        }
        cx.notify();
    }

    /// Loads the preset `delta` places after the current one, wrapping around.
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(config) = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(self.key)
            .cloned()
        else {
            return;
        };
        let entries = list_presets(&config.processor);
        if entries.is_empty() {
            hint(NO_PRESETS.to_owned(), cx);
            return;
        }
        let position = self
            .current
            .as_ref()
            .and_then(|loaded| entries.iter().position(|entry| entry.path == loaded.path));
        let last = entries.len() - 1;
        let next = match position {
            Some(at) => (at as isize + delta).rem_euclid(entries.len() as isize) as usize,
            None if delta > 0 => 0,
            None => last,
        };
        let path = entries[next].path.clone();
        self.load_file(&path, cx);
    }

    fn pick_save_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(self.key)
            .cloned()
        else {
            return;
        };
        let Some(folder) = preset_paths::user_dir(config.processor.as_str()) else {
            hint(presets::NO_FOLDER.to_owned(), cx);
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&folder) {
            hint(error.to_string(), cx);
            return;
        }
        let picked = cx.prompt_for_new_path(&folder, Some(NEW_PRESET_FILE));
        let key = self.key;
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(Ok(Some(path))) => this.save_to(key, with_extension(path), cx),
                Ok(Err(error)) => hint(error.to_string(), cx),
                _ => {}
            });
        })
        .detach();
    }

    fn save_to(&mut self, key: ProcessorKey, path: PathBuf, cx: &mut Context<Self>) {
        match presets::save_from(key, &path, cx) {
            Ok(preset) => {
                self.current = Some(LoadedPreset {
                    name: preset.name,
                    path,
                    config: preset.config,
                });
            }
            Err(error) => hint(error, cx),
        }
        cx.notify();
    }

    fn pick_preset_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(LOAD.into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.load_file(path, cx);
                    }
                }
                Ok(Err(error)) => hint(error.to_string(), cx),
                _ => {}
            });
        })
        .detach();
    }

    fn pick_sample(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(LOAD_SAMPLE.into()),
        });
        let key = self.key;
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |_, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        load_sample(key, path, cx);
                    }
                }
                Ok(Err(error)) => hint(error.to_string(), cx),
                _ => {}
            });
        })
        .detach();
    }
}

fn load_atlas(key: ProcessorKey, layer: usize, patch: Option<AtlasPatch>, cx: &mut App) {
    if let Err(error) = presets::load_atlas_layer(key, layer, patch, cx) {
        hint(error, cx);
    }
}

fn load_sample(key: ProcessorKey, path: &Path, cx: &mut App) {
    if let Err(error) = presets::load_sample(key, path, cx) {
        hint(error, cx);
    }
}

fn with_extension(mut path: PathBuf) -> PathBuf {
    if !preset_paths::is_preset(&path) {
        path.as_mut_os_string()
            .push(format!(".{}", preset_paths::EXTENSION));
    }
    path
}

fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}
