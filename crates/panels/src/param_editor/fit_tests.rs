//! How the drawn pages sit in a laptop's window.
#![allow(clippy::panic, reason = "test")]

use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};
use studio_core::{Channel, Edit, EffectSlot, EffectSlotId, MixerTrackIndex, ProcessorKey};
use studio_plugin::builtin::{FILAMENT_ID, PRISM_ID, SLICER_ID, factories};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorKind};
use studio_state::AppState;

use super::config::{BODY_ID, CHAR_WIDTH, PAGE_ID, TABS_ID};
use super::types::ParamEditor;

/// A 932 pixel window without its title bar.
const VIEWPORT: (f32, f32) = (1_440.0, 900.0);
/// Root font size that makes the test font, 0.6 em wide, as wide as
/// `CHAR_WIDTH` says the app's font is, so the same names wrap.
const REM: f32 = CHAR_WIDTH / 0.6 / 0.75;
/// Width of a knob's cell in Prism.
const PRISM_CELL: f32 = 46.0;
/// Rounding of the drawn sizes.
const SLACK: f32 = 1.0;
/// Editors with a page too long for [`VIEWPORT`], which scrolls. Every other
/// page shows whole.
const TALL: [&str; 2] = [SLICER_ID, FILAMENT_ID];

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

fn add(kind: ProcessorKind, config: ProcessorConfig, cx: &mut TestAppContext) -> ProcessorKey {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let (edit, key) = match kind {
                ProcessorKind::Instrument => {
                    let id = store.allocate_channel_id();
                    let channel = Channel::instrument(id, "Fit", config);
                    let index = store.project().channels.len();
                    (
                        Edit::AddChannel { channel, index },
                        ProcessorKey::Channel(id),
                    )
                }
                ProcessorKind::Effect => {
                    let id: EffectSlotId = store.allocate_effect_slot_id();
                    // Spread out, since an insert holds only a few effects.
                    let tracks = &store.project().mixer.tracks;
                    let free = (0..tracks.len()).min_by_key(|&at| tracks[at].effects.len());
                    let edit = Edit::AddEffect {
                        track: MixerTrackIndex(free.unwrap() as u16),
                        index: 0,
                        slot: EffectSlot::new(id, config),
                    };
                    (edit, ProcessorKey::Effect(id))
                }
            };
            store.apply(edit, cx).unwrap();
            key
        })
    })
}

fn show(
    key: ProcessorKey,
    cx: &mut TestAppContext,
) -> (Entity<ParamEditor>, &mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|_, cx| ParamEditor::new(key, cx));
    cx.update(|window, _| window.set_rem_size(px(REM)));
    cx.simulate_resize(size(px(VIEWPORT.0), px(VIEWPORT.1)));
    cx.run_until_parked();
    (editor, cx)
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(id)
}

#[gpui::test]
fn pages_fit_a_laptop_window_and_tabs_stay_put(cx: &mut TestAppContext) {
    start(cx);
    let mut cut = Vec::new();
    for factory in factories() {
        let info = factory.info().clone();
        let id = info.id.as_str().to_owned();
        let key = add(info.kind, ProcessorConfig::new(info.id), cx);
        let (editor, cx) = show(key, cx);
        let tabs = editor.read_with(cx, |editor, _| {
            editor
                .layout
                .as_ref()
                .map_or(0, |(_, layout)| layout.tabs.len())
        });
        let mut places = Vec::new();
        for tab in 0..tabs {
            editor.update(cx, |editor, cx| {
                editor.show_tab(tab);
                cx.notify();
            });
            cx.run_until_parked();
            let (Some(body), Some(page)) = (bounds(BODY_ID, cx), bounds(PAGE_ID, cx)) else {
                continue;
            };
            places.push((bounds(TABS_ID, cx), body));
            let over = f32::from(page.size.height - body.size.height);
            if over > SLACK {
                cut.push((id.clone(), tab, over));
            }
        }
        assert!(
            places.windows(2).all(|pair| pair[0] == pair[1]),
            "{id}: the tab strip or page box moves: {places:?}"
        );
        cx.update(|window, _| window.remove_window());
    }
    let bad: Vec<_> = cut
        .iter()
        .filter(|(id, ..)| !TALL.contains(&id.as_str()))
        .collect();
    assert!(bad.is_empty(), "cut at {VIEWPORT:?}: {bad:?}");
}

#[gpui::test]
fn prism_shows_a_cutoff_in_kilohertz_whole(cx: &mut TestAppContext) {
    start(cx);
    let mut config = ProcessorConfig::new(ProcessorId::new(PRISM_ID));
    let factory = factories()
        .into_iter()
        .find(|factory| factory.info().id == config.processor)
        .unwrap();
    let instance = factory.create(&config.state).unwrap();
    for param in instance.controller.params() {
        if param.name.ends_with("Cutoff") {
            config.state.set_param(param.id, Some(param.max));
        }
    }
    let key = add(ProcessorKind::Instrument, config, cx);
    let (_, cx) = show(key, cx);
    let shown = bounds("prism-value-Cutoff", cx).unwrap().size.width;
    let whole = cx.update(|window, _| {
        let text = "20.00 kHz";
        let mut style = window.text_style();
        style.font_size = gpui::rems(0.75).into();
        let runs = [style.to_run(text.len())];
        let size = style.font_size.to_pixels(window.rem_size());
        window
            .text_system()
            .shape_line(text.into(), size, &runs, None)
            .width
    });
    assert!(whole > px(PRISM_CELL), "{whole:?} would fit either way");
    assert!(shown >= whole - px(SLACK), "{shown:?} of {whole:?}");
}
