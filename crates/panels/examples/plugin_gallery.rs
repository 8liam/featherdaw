//! Renders every built-in's editor to PNG files, one per tab, without
//! opening a window: `cargo run -p studio-panels --example plugin_gallery --
//! <folder> [--theme=light] [id words]`. With words, only processors whose id
//! holds one of them are drawn. For looking over a layout change before and after.

#![allow(clippy::expect_used, reason = "developer tool")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, platform, px, size,
};
use image::imageops::crop_imm;
use studio_core::{Channel, Edit, EffectSlot, MixerTrackIndex, ProcessorKey, ThemeChoice};
use studio_panels::ParamEditor;
use studio_plugin::builtin::{PRISM_ID, TIDELINE_ID, editor_layout, factories};
use studio_plugin::{ProcessorConfig, ProcessorInfo, ProcessorKind, ProcessorState};
use studio_state::AppState;

/// Padding of the dialog around the editor.
const DIALOG_INSET: f32 = 16.0;
/// Height of the window an editor is drawn in, taller than any.
const WINDOW_HEIGHT: f32 = 1000.0;
/// Bytes per pixel of a capture.
const PIXEL: usize = 4;
/// Picks the theme the editors are drawn in.
const THEME_OPTION: &str = "--theme=";
const TRACK: MixerTrackIndex = MixerTrackIndex(1);

/// The editor as its dialog frames it.
struct Frame {
    editor: Entity<ParamEditor>,
    width: f32,
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = studio_ui::theme(cx).colors;
        div()
            .size_full()
            .bg(colors.background)
            .text_color(colors.text)
            .child(
                div()
                    .w(px(self.width))
                    .p(px(DIALOG_INSET))
                    .child(self.editor.clone()),
            )
    }
}

/// Adds a processor of `info` to the project.
fn add(info: &ProcessorInfo, cx: &mut HeadlessAppContext) -> ProcessorKey {
    let config = ProcessorConfig::new(info.id.clone());
    let kind = info.kind;
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let (edit, key) = match kind {
                ProcessorKind::Instrument => {
                    let id = store.allocate_channel_id();
                    let edit = Edit::AddChannel {
                        channel: Channel::instrument(id, "Gallery", config),
                        index: store.project().channels.len(),
                    };
                    (edit, ProcessorKey::Channel(id))
                }
                ProcessorKind::Effect => {
                    let id = store.allocate_effect_slot_id();
                    let edit = Edit::AddEffect {
                        track: TRACK,
                        slot: EffectSlot::new(id, config),
                        index: 0,
                    };
                    (edit, ProcessorKey::Effect(id))
                }
            };
            store.apply(edit, cx).expect("the processor is added");
            key
        })
    })
}

/// Saves tab `tab` of the editor of `key`, cropped to its content.
fn shoot(key: ProcessorKey, tab: usize, width: f32, path: &Path, cx: &mut HeadlessAppContext) {
    let window = cx
        .open_window(size(px(width), px(WINDOW_HEIGHT)), |_, cx| {
            let editor = cx.new(|cx| {
                let mut editor = ParamEditor::new(key, cx);
                editor.show_tab(tab);
                editor
            });
            cx.new(|_| Frame { editor, width })
        })
        .expect("a headless window opens");
    cx.run_until_parked();
    let shot = cx.capture_screenshot(window.into()).expect("it draws");
    let scale = shot.height() as f32 / WINDOW_HEIGHT;
    let rows: Vec<&[u8]> = shot
        .as_raw()
        .chunks_exact(shot.width() as usize * PIXEL)
        .collect();
    let empty = rows.last().copied().unwrap_or_default();
    let content = rows
        .iter()
        .rposition(|line| *line != empty)
        .map_or(0, |row| row + 1);
    let height = (content as u32 + (DIALOG_INSET * scale) as u32).min(shot.height());
    crop_imm(&shot, 0, 0, shot.width(), height)
        .to_image()
        .save(path)
        .expect("the picture is written");
    cx.update_window(window.into(), |_, window, _| window.remove_window())
        .expect("the window closes");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(folder) = args.next().map(PathBuf::from) else {
        eprintln!("usage: plugin_gallery <folder> [--theme=light] [id words]");
        std::process::exit(2);
    };
    let (options, only): (Vec<String>, Vec<String>) =
        args.partition(|word| word.starts_with(THEME_OPTION));
    let theme = options.last().map_or(ThemeChoice::default(), |option| {
        let name = &option[THEME_OPTION.len()..];
        ThemeChoice::ALL
            .into_iter()
            .find(|choice| format!("{choice:?}").eq_ignore_ascii_case(name))
            .expect("a theme of that name")
    });
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let mut cx = HeadlessAppContext::with_platform(
        platform::current_platform(true).text_system(),
        Arc::new(studio_ui::Assets),
        platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_ui::set_theme(theme, cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    for factory in factories() {
        let info = factory.info();
        let id = info.id.as_str();
        if !only.is_empty() && !only.iter().any(|word| id.contains(word.as_str())) {
            continue;
        }
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let layout = editor_layout(id, instance.controller.params());
        // Prism and Tideline draw pages of their own instead of the tabs.
        let tabs = if matches!(id, PRISM_ID | TIDELINE_ID) {
            1
        } else {
            layout.tabs.len()
        };
        let width = ParamEditor::dialog_width(Some(id));
        let key = add(info, &mut cx);
        cx.run_until_parked();
        let name = id.rsplit('.').next().unwrap_or(id);
        for tab in 0..tabs {
            let path = folder.join(format!("{name}-{}.png", tab + 1));
            shoot(key, tab, width, &path, &mut cx);
        }
        // Take it out again: a mixer track holds only so many effects.
        cx.update(|cx| {
            let project = AppState::global(cx).project.clone();
            project.update(cx, |store, cx| store.undo(cx));
        });
    }
}
