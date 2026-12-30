//! Draws the whole main window to a PNG file without opening one, for
//! looking over a layout change before and after.
//!
//! `WINDOW_SHOT=/tmp/window.png cargo test -p featherdaw window_shot --
//! --ignored --nocapture`
//!
//! | Variable | Sets |
//! | --- | --- |
//! | `WINDOW_SHOT` | The PNG file to write |
//! | `WINDOW_SHOT_PANELS` | Open panels as in `playlist,browser,mixer` |
//! | `WINDOW_SHOT_THEME` | `dark`, `light`, `classic` or `lagoon` |
//! | `WINDOW_SHOT_SIZE` | Window size in logical pixels, as in `1440x900` |
//! | `WINDOW_SHOT_SCALE` | Picture pixels per logical pixel |
//! | `WINDOW_SHOT_LAYOUT` | `default` for the panel positions of a new project |
//! | `WINDOW_SHOT_PROJECT` | A project file to show, panels included, instead of the demo |
//! | `WINDOW_SHOT_PATTERN` | Name of the pattern to select. The last one by default |
//! | `WINDOW_SHOT_PLUGINS` | Processor ids to add to the project and open, split by commas |
//! | `WINDOW_SHOT_DRAG` | A drag to hold while the picture is taken: `640,155,300,400` presses at the first point and moves to the second |

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{HeadlessAppContext, PlatformTextSystem, platform};
use studio_core::{Channel, EffectSlot, MixerTrackIndex, ProcessorKey, ThemeChoice};
use studio_panels::ParamEditor;
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind};
use studio_state::ChannelSelection;

use super::*;

mod demo;

const OUT: &str = "WINDOW_SHOT";
const PANELS: &str = "WINDOW_SHOT_PANELS";
const THEME: &str = "WINDOW_SHOT_THEME";
const SIZE: &str = "WINDOW_SHOT_SIZE";
const SCALE: &str = "WINDOW_SHOT_SCALE";
const LAYOUT: &str = "WINDOW_SHOT_LAYOUT";
const PROJECT: &str = "WINDOW_SHOT_PROJECT";
const PATTERN: &str = "WINDOW_SHOT_PATTERN";
const PLUGINS: &str = "WINDOW_SHOT_PLUGINS";
const DRAG: &str = "WINDOW_SHOT_DRAG";
const DEFAULT_LAYOUT: &str = "default";
const DEFAULT_SIZE: (f32, f32) = (2000.0, 1125.0);
/// Lets the engine bridge poll and the window settle.
const SETTLE: Duration = Duration::from_millis(100);
const SETTLE_ROUNDS: usize = 5;

/// Panels shown when `WINDOW_SHOT_PANELS` is not set.
const SHOWN: [PanelKind; 4] = [
    PanelKind::Playlist,
    PanelKind::Browser,
    PanelKind::ChannelRack,
    PanelKind::PianoRoll,
];
/// Panel corners and sizes inside the desk of a 2000x1125 window: the rack
/// over the bottom left, the piano roll at the right, the mixer between.
const PLACED: [(PanelKind, [f32; 4]); 3] = [
    (PanelKind::ChannelRack, [44.0, 590.0, 530.0, 254.0]),
    (PanelKind::PianoRoll, [940.0, 80.0, 800.0, 716.0]),
    (PanelKind::Mixer, [44.0, 560.0, 1200.0, 440.0]),
];

fn option(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The choice whose name is `word`, in any case.
fn named<T: std::fmt::Debug + Copy>(choices: &[T], word: &str) -> T {
    *choices
        .iter()
        .find(|choice| format!("{choice:?}").eq_ignore_ascii_case(word.trim()))
        .expect("a panel or theme name")
}

/// Adds the processor `id` to the project: an instrument on a new channel, an
/// effect on insert 1. Returns its key and name.
pub(super) fn add_plugin(id: &str, cx: &mut App) -> (ProcessorKey, String) {
    let app = AppState::global(cx);
    let id = ProcessorId::new(id);
    let registry = app.engine.read(cx).processors().registry();
    let info = registry.get(&id).expect("a processor id").info().clone();
    let config = ProcessorConfig::new(id);
    let project = app.project.clone();
    let key = project.update(cx, |store, cx| {
        let (edit, key) = match info.kind {
            ProcessorKind::Instrument => {
                let id = store.allocate_channel_id();
                let channel = Channel::instrument(id, &info.name, config);
                let index = store.project().channels.len();
                (
                    Edit::AddChannel { channel, index },
                    ProcessorKey::Channel(id),
                )
            }
            ProcessorKind::Effect => {
                let id = store.allocate_effect_slot_id();
                let edit = Edit::AddEffect {
                    track: MixerTrackIndex(1),
                    slot: EffectSlot::new(id, config),
                    index: 0,
                };
                (edit, ProcessorKey::Effect(id))
            }
        };
        store.apply(edit, cx).unwrap();
        key
    });
    (key, info.name)
}

/// The text system of the platform. The macOS platform only starts on the main
/// thread, which the test runner keeps, so its text system is built directly.
fn text_system() -> Arc<dyn PlatformTextSystem> {
    #[cfg(target_os = "macos")]
    return Arc::new(gpui_apple::AppleTextSystem::new());
    #[cfg(not(target_os = "macos"))]
    return platform::current_platform(true).text_system();
}

#[test]
#[ignore = "developer tool; set WINDOW_SHOT to a PNG path"]
fn window_shot() {
    let out = option(OUT).expect("WINDOW_SHOT names the PNG file to write");
    let kinds = DEFAULT_PANELS.map(|panel| panel.kind);
    let shown: Vec<PanelKind> = option(PANELS).map_or(SHOWN.to_vec(), |list| {
        list.split(',').map(|word| named(&kinds, word)).collect()
    });
    let theme = option(THEME).map_or(ThemeChoice::Dark, |word| named(&ThemeChoice::ALL, &word));
    let (width, height) = option(SIZE).map_or(DEFAULT_SIZE, |size| {
        let (width, height) = size.split_once('x').expect("a size like 2000x1125");
        (width.parse().unwrap(), height.parse().unwrap())
    });
    let scale = option(SCALE).map_or(1.0, |scale| scale.parse().unwrap());
    let placed: &[_] = if option(LAYOUT).as_deref() == Some(DEFAULT_LAYOUT) {
        &[]
    } else {
        &PLACED
    };

    let folder = tempfile::tempdir().unwrap();
    let path = option(PROJECT).map_or_else(
        || {
            let path = folder.path().join("window-shot.osp");
            studio_project::save_project(&demo::project(placed, &shown), &path).unwrap();
            path
        },
        PathBuf::from,
    );
    let wanted = option(PATTERN);

    let mut cx = HeadlessAppContext::with_platform(
        text_system(),
        Arc::new(studio_ui::Assets),
        platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_ui::set_theme(theme, cx);
        studio_utils::paths::isolate_config_dir();
        let engine = Recorder {
            commands: Commands::default(),
            state: EngineState::default(),
        };
        AppState::init(cx, Some(Box::new(engine)));
        cx.bind_keys(keymap::key_bindings());
    });
    let window = cx
        .open_window(gpui::size(px(width), px(height)), |window, cx| {
            let launch = Launch {
                options: LaunchOptions {
                    project: Some(path),
                    song: true,
                    ..LaunchOptions::default()
                },
                started: Instant::now(),
                settings: AppSettings::default(),
                audio_error: None,
                midi: Rc::new(crate::audio::midi::Midir),
                autosave: None,
            };
            let workspace = cx.new(|cx| Workspace::new(launch, window, cx));
            let host = studio_ui::TooltipHost::mount(workspace, window, cx);
            cx.new(|cx| Root::new(host, window, cx))
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), scale);
    let settle = |cx: &mut HeadlessAppContext| {
        for _ in 0..SETTLE_ROUNDS {
            cx.advance_clock(SETTLE);
            cx.run_until_parked();
        }
    };
    settle(&mut cx);
    cx.update(|cx| {
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        assert!(!project.playlist.clips.is_empty(), "the song did not open");
        let selected = wanted
            .as_ref()
            .map_or(project.patterns.last(), |name| {
                project.patterns.iter().find(|p| p.name == *name)
            })
            .expect("a pattern of that name");
        let (pattern, channel) = (selected.id, selected.lanes[0].channel);
        state.workspace.clone().update(cx, |workspace, cx| {
            workspace.set_current_pattern(pattern, cx);
            workspace.set_selected_channels(ChannelSelection::from_slice(&[channel]), cx);
        });
    });
    settle(&mut cx);
    for id in option(PLUGINS).iter().flat_map(|list| list.split(',')) {
        cx.update(|cx| {
            let (key, name) = add_plugin(id, cx);
            ParamEditor::open(key, name, cx);
        });
        settle(&mut cx);
        // Menus and dialogs fade in on the real clock.
        std::thread::sleep(SETTLE * SETTLE_ROUNDS as u32);
        settle(&mut cx);
    }
    if let Some(drag) = option(DRAG) {
        let at: Vec<f32> = drag.split(',').map(|part| part.parse().unwrap()).collect();
        let [from_x, from_y, to_x, to_y] =
            <[f32; 4]>::try_from(at).expect("a drag like 640,155,300,400");
        cx.update_window(window.into(), |_, window, cx| {
            let left = MouseButton::Left;
            window.dispatch_event(
                gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                    position: point(px(from_x), px(from_y)),
                    button: left,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position: point(px(to_x), px(to_y)),
                    pressed_button: Some(left),
                    ..Default::default()
                }),
                cx,
            );
        })
        .unwrap();
        settle(&mut cx);
    }
    cx.capture_screenshot(window.into())
        .unwrap()
        .save(&out)
        .unwrap();
    println!("wrote {out}");
}
