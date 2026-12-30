//! The wrapper bar: plugin name, preset arrows and menu, detach;
//! and the file row of the Sampler and of Prism.

use std::path::{Path, PathBuf};
use studio_ui::TooltipExt as _;

use gpui::component::Sizable as _;
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::progress::Progress;

use gpui::{
    AnyElement, App, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};
use studio_core::{ProcessorKey, SampleTarget};
use studio_library::presets as preset_paths;
use studio_plugin::builtin::{
    ATLAS_BUILTIN_PATCHES, ATLAS_ID, ATLAS_PATCH_EXTENSIONS, AtlasPatch, AtlasState, FILAMENT_ID,
    GRAIN_ID, PRISM_ID, SAMPLER_ID, WAVETABLE_ID, resynthesis_file, sample_file, sample_name,
    wavetable_name,
};
use studio_plugin::{ProcessorConfig, RandomAmount};
use studio_project::{list_presets, load_preset};
use studio_state::{AppState, DraggedSample, PitchSource};
use studio_ui::ControlExt as _;
use studio_ui::{FlGlyph, FlIcon, ThemeColors};

use super::compare::Slot;
use super::config::*;
use super::types::ParamEditor;
use crate::presets::{self, LoadedPreset};

impl ParamEditor {
    /// The FL-style wrapper bar: plugin name, then the controls. An editor in
    /// a panel has them in the title bar instead.
    pub(super) fn wrapper_bar(
        &self,
        config: &ProcessorConfig,
        window_state: Option<bool>,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(BAR_PADDING))
            .h(px(BAR_HEIGHT))
            .px(px(BAR_PADDING))
            .rounded(px(SECTION_CORNER))
            .bg(colors.title_bar)
            .border_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(colors.text)
                    .child(self.title.clone()),
            )
            .children(self.bar_controls(config, window_state, cx))
            .into_any_element()
    }

    /// Preset browser, arrows and menu, compare and randomize, then the
    /// detach button of a plugin with its own editor.
    pub(super) fn bar_controls(
        &self,
        config: &ProcessorConfig,
        window_state: Option<bool>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let this = cx.entity().downgrade();
        let processor = config.processor.clone();
        let current = self.current.as_ref().map(|loaded| loaded.path.clone());
        let label = self.preset_label(config);
        let menu = studio_ui::button(PRESET_MENU)
            .xsmall()
            .w(px(PRESET_MENU_WIDTH))
            .label(label)
            .tip(MENU_TOOLTIP)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, _| {
                let (save, save_file, load) = (this.clone(), this.clone(), this.clone());
                let mut menu = menu
                    .scrollable(true)
                    .max_h(px(PRESET_MENU_HEIGHT))
                    .item(PopupMenuItem::new(SAVE).on_click(move |_, window, cx| {
                        save.update(cx, |editor, cx| editor.open_save_form(window, cx))
                            .ok();
                    }))
                    .item(
                        PopupMenuItem::new(SAVE_FILE).on_click(move |_, window, cx| {
                            save_file
                                .update(cx, |editor, cx| editor.pick_save_path(window, cx))
                                .ok();
                        }),
                    )
                    .item(PopupMenuItem::new(LOAD).on_click(move |_, window, cx| {
                        load.update(cx, |editor, cx| editor.pick_preset_file(window, cx))
                            .ok();
                    }))
                    .separator();
                let entries = list_presets(&processor);
                if entries.is_empty() {
                    return menu.label(NO_PRESETS);
                }
                let mut previous = None;
                for entry in entries {
                    if previous.is_some_and(|source| source != entry.source) {
                        menu = menu.separator();
                    }
                    previous = Some(entry.source);
                    let (this, path) = (this.clone(), entry.path.clone());
                    let label = if entry.favourite {
                        format!("{FAVOURITE_MARK}{}", entry.name)
                    } else {
                        entry.name
                    };
                    menu = menu.item(
                        PopupMenuItem::new(label)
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
        let key = self.key;
        let title = self.title.clone();
        let detach = window_state.map(|open| {
            glyph_button(DETACH_ID, FlIcon::Detach, PLUGIN_WINDOW_TOOLTIP, open, cx)
                .on_click(move |_, _, cx| toggle_plugin_window(key, &title, cx))
        });
        let browse = glyph_button(
            BROWSE_ID,
            FlIcon::Browser,
            BROWSE_TOOLTIP,
            self.browser.is_some(),
            cx,
        )
        .on_click(cx.listener(|this, _, window, cx| this.toggle_browser(window, cx)));
        let previous = glyph_button(
            "preset-previous",
            FlIcon::Previous,
            PREVIOUS_TOOLTIP,
            false,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx)));
        let next = glyph_button("preset-next", FlIcon::Next, NEXT_TOOLTIP, false, cx)
            .on_click(cx.listener(|this, _, _, cx| this.step(1, cx)));
        [
            browse.into_any_element(),
            previous.into_any_element(),
            div()
                .debug_selector(|| PRESET_MENU.into())
                .child(menu)
                .into_any_element(),
            next.into_any_element(),
            self.compare_buttons(cx),
            self.random_menu(),
        ]
        .into_iter()
        .chain(detach.map(|detach| detach.into_any_element()))
        .collect()
    }

    /// The A and B compare buttons and the copy button between them.
    fn compare_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.ab.active;
        let slot = |id, label, slot: Slot, cx: &mut Context<Self>| {
            text_button(id, label, COMPARE_TOOLTIP, active == slot, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.compare(slot, cx)))
        };
        div()
            .flex()
            .items_center()
            .child(slot(COMPARE_A_ID, COMPARE_A, Slot::A, cx))
            .child(
                text_button(
                    COMPARE_COPY_ID,
                    COMPARE_COPY,
                    COMPARE_COPY_TOOLTIP,
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.copy_compare(cx))),
            )
            .child(slot(COMPARE_B_ID, COMPARE_B, Slot::B, cx))
            .into_any_element()
    }

    /// The randomize menu: a subtle or a wild change.
    fn random_menu(&self) -> AnyElement {
        let key = self.key;
        studio_ui::button(RANDOM_ID)
            .xsmall()
            .w(px(RANDOM_WIDTH))
            .label(RANDOM_LABEL)
            .tip(RANDOM_TOOLTIP)
            .dropdown_menu(move |menu, _, _| {
                [
                    (RANDOM_SUBTLE, RandomAmount::Subtle),
                    (RANDOM_WILD, RandomAmount::Wild),
                ]
                .into_iter()
                .fold(menu, |menu, (label, amount)| {
                    menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        if let Err(error) = presets::randomize(key, amount, cx) {
                            hint(error, cx);
                        }
                    }))
                })
            })
            .into_any_element()
    }

    /// The name of the last preset loaded or saved, marked once the
    /// settings differ from it.
    pub(super) fn preset_label(&self, config: &ProcessorConfig) -> String {
        match &self.current {
            Some(loaded) if loaded.config.state != config.state => {
                format!("{}{MODIFIED_MARK}", loaded.name)
            }
            Some(loaded) => loaded.name.clone(),
            None => PRESETS_LABEL.to_owned(),
        }
    }

    /// The file the Sampler, Grain Cloud or Filament plays, with a load button, or nothing for other
    /// processors. A sample dragged from the browser onto the row loads too.
    pub(super) fn sampler_row(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (label, tooltip, name) = match config.processor.as_str() {
            SAMPLER_ID | GRAIN_ID => (
                LOAD_SAMPLE,
                LOAD_SAMPLE_TOOLTIP,
                sample_name(&config.state.blob),
            ),
            FILAMENT_ID => (
                LOAD_RESYNTHESIS,
                LOAD_RESYNTHESIS_TOOLTIP,
                sample_file(&config.state.blob).map_or_else(
                    || NO_RESYNTHESIS.to_owned(),
                    |_| sample_name(&config.state.blob),
                ),
            ),
            _ => return None,
        };
        let key = self.key;
        let analysis = analysis(key, config, cx);
        let name = match &analysis {
            Some((file, _)) => format!("{ANALYZING} {file}"),
            None => name,
        };
        let editable = (config.processor.as_str() == SAMPLER_ID)
            .then(|| sample_file(&config.state.blob))
            .flatten();
        let pitch = editable.clone().map(|path| {
            studio_ui::button(EDIT_PITCH_ID)
                .small()
                .label(EDIT_PITCH)
                .tip(EDIT_PITCH_TOOLTIP)
                .on_click(move |_, _, cx| {
                    let source = PitchSource {
                        path: path.clone(),
                        clip: None,
                    };
                    let workspace = AppState::global(cx).workspace.clone();
                    workspace.update(cx, |state, cx| state.open_pitch_editor(source, cx));
                })
        });
        let edit = editable.map(|path| {
            studio_ui::button(EDIT_SAMPLE_ID)
                .small()
                .label(EDIT_SAMPLE)
                .tip(EDIT_SAMPLE_TOOLTIP)
                .on_click(move |_, _, cx| {
                    let workspace = AppState::global(cx).workspace.clone();
                    let target = match key {
                        ProcessorKey::Channel(channel) => Some(SampleTarget::Channel(channel)),
                        // A slot or a plugin inside a chain has no
                        // sample of its own to point at the result.
                        ProcessorKey::Effect(_)
                        | ProcessorKey::ChannelNode { .. }
                        | ProcessorKey::EffectNode { .. } => None,
                    };
                    workspace.update(cx, |state, cx| {
                        state.open_audio_editor(path.clone(), target, cx);
                    });
                })
        });
        Some(
            div()
                .id(SAMPLE_NAME_ID)
                .debug_selector(|| SAMPLE_NAME_ID.into())
                .flex()
                .items_center()
                .gap_2()
                .on_drop(cx.listener(move |_, sample: &DraggedSample, _, cx| {
                    load_sample(key, &sample.path, cx);
                    cx.stop_propagation();
                }))
                .child(
                    studio_ui::button("sampler-load")
                        .small()
                        .label(label)
                        .tip(tooltip)
                        .on_click(cx.listener(|this, _, window, cx| this.pick_sample(window, cx))),
                )
                .children(edit)
                .children(pitch)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(colors.text_muted)
                        .child(SharedString::from(name)),
                )
                .children(analysis.map(|(_, share)| {
                    div()
                        .w(px(ANALYSIS_WIDTH))
                        .child(Progress::new(ANALYSIS_ID).value(share * 100.0))
                }))
                .into_any_element(),
        )
    }

    /// One row per Prism or Wavetable oscillator: load and clear buttons and the
    /// imported wavetable's name, or nothing for other processors. A sample
    /// dragged from the browser onto a row loads into that oscillator.
    pub(super) fn wavetable_rows(
        &self,
        config: &ProcessorConfig,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let oscillators = match config.processor.as_str() {
            PRISM_ID => PRISM_OSCILLATORS,
            WAVETABLE_ID => WAVETABLE_OSCILLATORS,
            _ => return None,
        };
        let key = self.key;
        let rows = oscillators.iter().enumerate().map(|(index, name)| {
            div()
                .id((WAVETABLE_ROW_ID, index))
                .flex()
                .items_center()
                .gap_2()
                .on_drop(cx.listener(move |_, sample: &DraggedSample, _, cx| {
                    load_wavetable(key, index, Some(&sample.path), cx);
                    cx.stop_propagation();
                }))
                .child(
                    studio_ui::button((WAVETABLE_LOAD_ID, index))
                        .small()
                        .label(format!("{LOAD_WAVETABLE} {name}"))
                        .tip(LOAD_WAVETABLE_TOOLTIP)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.pick_wavetable(index, window, cx);
                        })),
                )
                .child(
                    studio_ui::button((WAVETABLE_CLEAR_ID, index))
                        .small()
                        .label(CLEAR_WAVETABLE)
                        .tip(CLEAR_WAVETABLE_TOOLTIP)
                        .on_click(move |_, _, cx| load_wavetable(key, index, None, cx)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(colors.text_muted)
                        .child(SharedString::from(wavetable_name(
                            &config.state.blob,
                            index,
                        ))),
                )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(rows)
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
                studio_ui::button((ATLAS_LAYER_ID, index))
                    .small()
                    .w(px(ATLAS_MENU_WIDTH))
                    .label(atlas_layer_label(index, &label))
                    .tip(ATLAS_LAYER_TOOLTIP)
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
    pub(super) fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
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

    fn pick_wavetable(&mut self, oscillator: usize, _: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(LOAD_WAVETABLE.into()),
        });
        let key = self.key;
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |_, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        load_wavetable(key, oscillator, Some(path), cx);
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

/// The name and progress of the file being analyzed for the Filament at
/// `key`: one on its way there, or the one it already names.
fn analysis(key: ProcessorKey, config: &ProcessorConfig, cx: &App) -> Option<(String, f32)> {
    let engine = AppState::global(cx).engine.read(cx);
    let path = match engine.loading(key) {
        Some(path) => path.to_path_buf(),
        None => resynthesis_file(config)?,
    };
    let share = engine.analysis_progress(&path)?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some((name, share))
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

fn load_wavetable(key: ProcessorKey, oscillator: usize, path: Option<&Path>, cx: &mut App) {
    if let Err(error) = presets::load_wavetable(key, oscillator, path, cx) {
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

pub(super) fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}

/// A small FL glyph button for the wrapper bar.
fn glyph_button(
    id: &'static str,
    icon: FlIcon,
    tooltip: &'static str,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = studio_ui::theme(cx).colors;
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex_shrink_0()
        .size(px(GLYPH_BUTTON))
        .rounded(px(GLYPH_CORNER))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(active, |button| button.bg(colors.hover))
        .hover(move |style| style.bg(colors.hover))
        .tip(tooltip)
        .control(Role::Button, cx)
        .child(FlGlyph::new(icon).size(px(GLYPH_SIZE)).color(if active {
            colors.accent
        } else {
            colors.text
        }))
}

/// A small text button for the wrapper bar, such as the A/B slots.
fn text_button(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = studio_ui::theme(cx).colors;
    div()
        .id(id)
        .flex_shrink_0()
        .h(px(GLYPH_BUTTON))
        .min_w(px(TEXT_BUTTON_WIDTH))
        .rounded(px(GLYPH_CORNER))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_xs()
        .when(active, |button| button.bg(colors.hover))
        .hover(move |style| style.bg(colors.hover))
        .tip(tooltip)
        .control(Role::Button, cx)
        .text_color(if active { colors.accent } else { colors.text })
        .child(label)
}

/// Opens or closes the plugin's own editor; the controls stay as the
/// fallback.
fn toggle_plugin_window(key: ProcessorKey, title: &str, cx: &mut App) {
    let engine = AppState::global(cx).engine.clone();
    let result = engine.update(cx, |engine, cx| {
        let result = engine
            .processors_mut()
            .controller_mut(key)
            .map_or(Ok(()), |controller| {
                if controller.editor_open() {
                    controller.close_editor();
                    Ok(())
                } else {
                    controller.open_editor(title)
                }
            });
        cx.notify();
        result
    });
    if let Err(error) = result {
        hint(error.to_string(), cx);
    }
}
