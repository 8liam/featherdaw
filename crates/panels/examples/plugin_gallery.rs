//! Renders every built-in's editor to PNG files, one per tab, without
//! opening a window: `cargo run -p studio-panels --example plugin_gallery --
//! <folder> [--theme=light] [id words]`. With words, only processors whose id
//! holds one of them are drawn. For looking over a layout change before and after.
//!
//! With `--site` it takes the site's pictures instead: one WebP file per
//! built-in, of the preset, tab and sound `plugin_gallery/config.rs` picks,
//! while a song plays through it. This needs `cwebp`, and fails when a
//! built-in has no picture.

#![allow(clippy::expect_used, reason = "developer tool")]

#[path = "plugin_gallery/config.rs"]
mod config;
#[path = "plugin_gallery/stage.rs"]
mod stage;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, platform, px, size,
};
use image::RgbaImage;
use image::imageops::crop_imm;
use studio_core::{Channel, Edit, EffectSlot, MixerTrackIndex, ProcessorKey, ThemeChoice};
use studio_panels::ParamEditor;
use studio_plugin::builtin::{PRISM_ID, TIDELINE_ID, editor_layout, factories};
use studio_plugin::{ProcessorConfig, ProcessorInfo, ProcessorKind, ProcessorState};
use studio_state::AppState;

use config::{FRAME_RATE, MAX_WIDTH, SAMPLE_RATE, SCALE, SHOTS, Shot, WEBP_QUALITY};
use stage::Stage;

/// Padding of the dialog around the editor.
const DIALOG_INSET: f32 = 16.0;
/// Height of the window an editor is drawn in, taller than any.
const WINDOW_HEIGHT: f32 = 1000.0;
/// Bytes per pixel of a capture.
const PIXEL: usize = 4;
/// Picks the theme the editors are drawn in.
const THEME_OPTION: &str = "--theme=";
/// Takes the site's pictures.
const SITE_OPTION: &str = "--site";
/// Height of the window a site picture is taken in: nothing scrolls.
const SITE_HEIGHT: f32 = 1600.0;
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
    crop(&shot, shot.height() as f32 / WINDOW_HEIGHT)
        .save(path)
        .expect("the picture is written");
    cx.update_window(window.into(), |_, window, _| window.remove_window())
        .expect("the window closes");
}

/// `shot` down to the last row that holds something, with the padding of the
/// other sides under it.
fn crop(shot: &RgbaImage, scale: f32) -> RgbaImage {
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
    crop_imm(shot, 0, 0, shot.width(), height).to_image()
}

/// Plays `shot` and saves its editor at `path`.
fn shoot_playing(
    info: &ProcessorInfo,
    shot: &Shot,
    path: &Path,
    stage: &mut Stage,
    cx: &mut HeadlessAppContext,
) -> Result<(), String> {
    let key = stage::set_up(info, shot, cx)?;
    stage.start(cx);
    let width = ParamEditor::dialog_width(Some(info.id.as_str()));
    let window = cx
        .open_window(size(px(width), px(SITE_HEIGHT)), |_, cx| {
            let editor = cx.new(|cx| {
                let mut editor = ParamEditor::new(key, cx);
                editor.show_tab(shot.tab);
                editor
            });
            cx.new(|_| Frame { editor, width })
        })
        .map_err(|error| error.to_string())?;
    cx.simulate_window_scale_factor_change(window.into(), SCALE);
    for _ in 0..(shot.seconds * FRAME_RATE as f32) as usize {
        stage.advance(cx);
        // Live displays take in what played on every repaint.
        cx.update_window(window.into(), |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .map_err(|error| error.to_string())?;
    }
    let picture = cx
        .capture_screenshot(window.into())
        .map_err(|error| error.to_string())?;
    let png = path.with_extension("png");
    let picture = crop(&picture, SCALE);
    picture.save(&png).map_err(|error| error.to_string())?;
    let mut encoder = Command::new("cwebp");
    encoder.args(["-quiet", "-q", WEBP_QUALITY, "-m", "6", "-sharp_yuv"]);
    if picture.width() > MAX_WIDTH {
        // A height of 0 keeps the shape.
        encoder.args(["-resize", &MAX_WIDTH.to_string(), "0"]);
    }
    let encoded = encoder
        .arg(&png)
        .arg("-o")
        .arg(path)
        .status()
        .map_err(|error| format!("cwebp: {error}"))?;
    std::fs::remove_file(&png).map_err(|error| error.to_string())?;
    if !encoded.success() {
        return Err(format!("cwebp: {encoded}"));
    }
    cx.update_window(window.into(), |_, window, _| window.remove_window())
        .map_err(|error| error.to_string())
}

/// Id without the prefix every built-in shares.
fn short_id(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

/// Takes the site's pictures, then reads the folder back. Returns what went
/// wrong. A built-in without a picture is a problem even when it was not
/// asked for.
fn shoot_site(
    folder: &Path,
    wanted: impl Fn(&str) -> bool,
    stage: &mut Stage,
    cx: &mut HeadlessAppContext,
) -> Vec<String> {
    let mut problems = Vec::new();
    for factory in factories() {
        let info = factory.info();
        let id = short_id(info.id.as_str());
        let path = folder.join(format!("{id}.webp"));
        if wanted(info.id.as_str()) {
            let taken = SHOTS
                .iter()
                .find(|shot| shot.id == id)
                .ok_or_else(|| "no shot in config.rs".to_owned())
                .and_then(|shot| shoot_playing(info, shot, &path, stage, cx));
            if let Err(problem) = taken {
                problems.push(format!("{id}: {problem}"));
            }
            undo(cx);
        }
        if !std::fs::metadata(&path).is_ok_and(|file| file.len() > 0) {
            problems.push(format!("{id}: no picture at {}", path.display()));
        }
    }
    problems
}

/// Takes the last processor out again: a mixer track holds only so many
/// effects.
fn undo(cx: &mut HeadlessAppContext) {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| store.undo(cx));
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(folder) = args.next().map(PathBuf::from) else {
        eprintln!("usage: plugin_gallery <folder> [--theme=light] [--site] [id words]");
        std::process::exit(2);
    };
    let (options, only): (Vec<String>, Vec<String>) = args.partition(|word| word.starts_with("--"));
    let site = options.iter().any(|option| option == SITE_OPTION);
    let options: Vec<String> = options
        .into_iter()
        .filter(|option| option.starts_with(THEME_OPTION))
        .collect();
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
        if !site {
            AppState::init_demo(cx);
        }
    });
    let wanted = |id: &str| only.is_empty() || only.iter().any(|word| id.contains(word.as_str()));
    if site {
        let (mut stage, engine) = Stage::new();
        cx.update(|cx| {
            AppState::init(cx, Some(engine));
            let engine = AppState::global(cx).engine.clone();
            engine.update(cx, |bridge, _| bridge.set_sample_rate(SAMPLE_RATE));
        });
        let problems = shoot_site(&folder, wanted, &mut stage, &mut cx);
        for problem in &problems {
            eprintln!("{problem}");
        }
        std::process::exit(i32::from(!problems.is_empty()));
    }
    for factory in factories() {
        let info = factory.info();
        let id = info.id.as_str();
        if !wanted(id) {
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
        let name = short_id(id);
        for tab in 0..tabs {
            let path = folder.join(format!("{name}-{}.png", tab + 1));
            shoot(key, tab, width, &path, &mut cx);
        }
        undo(&mut cx);
    }
}
