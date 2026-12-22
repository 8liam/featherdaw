#![allow(clippy::panic, reason = "test")]

use std::borrow::Cow;

use gpui::{Modifiers, MouseButton, MouseDownEvent, Point, TestAppContext, VisualTestContext, px};
use studio_analysis::slices::SliceMode;
use studio_core::{Channel, ChannelId, ClipSource, Edit, EditLabel, ProcessorKey};
use studio_plugin::builtin::{SLICER_ID, SlicerLoop};
use studio_plugin::{ProcessorConfig, ProcessorId};
use studio_state::AppState;
use studio_ui::SampleView;

use super::config::SLICER_WAVE_ID;
use super::types::ParamEditor;

const RATE: u32 = 48_000;

/// One second of noise, cut into four.
fn add_slicer(dir: &std::path::Path, cx: &mut TestAppContext) -> ChannelId {
    let path = dir.join("loop.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..RATE {
        writer
            .write_sample((frame.wrapping_mul(7_919) % 20_000) as i16 - 10_000)
            .unwrap();
    }
    writer.finalize().unwrap();
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let index = store.project().channels.len();
            let id = store.allocate_channel_id();
            let mut config = ProcessorConfig::new(ProcessorId::new(SLICER_ID));
            let starts = [0, 12_000, 24_000, 36_000];
            config.state.blob = SlicerLoop::new(&path, RATE, u64::from(RATE), &starts).blob();
            store
                .apply(
                    Edit::Batch {
                        label: EditLabel(Cow::Borrowed("Add")),
                        edits: vec![Edit::AddChannel {
                            channel: Channel::instrument(id, "Loop", config),
                            index,
                        }],
                    },
                    cx,
                )
                .unwrap();
            id
        })
    })
}

fn starts(channel: ChannelId, cx: &mut VisualTestContext) -> Vec<u64> {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let config = project.channel(channel).unwrap().processor().unwrap();
        SlicerLoop::from_blob(&config.state.blob).unwrap().starts
    })
}

#[gpui::test]
fn markers_are_moved_added_and_removed_with_the_mouse(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let channel = add_slicer(dir.path(), cx);
    let (editor, cx) =
        cx.add_window_view(|_, cx| ParamEditor::new(ProcessorKey::Channel(channel), cx));
    cx.run_until_parked();
    let wave = cx.debug_bounds(SLICER_WAVE_ID).unwrap();
    let width = f32::from(wave.size.width) - 2.0 * SampleView::INSET;
    let at = |share: f32| {
        Point::new(
            wave.origin.x + px(SampleView::INSET + width * share),
            wave.center().y,
        )
    };
    let near = |found: u64, wanted: u64| {
        let pixel = f64::from(RATE) / f64::from(width);
        assert!(
            (found as f64 - wanted as f64).abs() <= pixel,
            "{found} is not near {wanted}"
        );
    };
    let plain = Modifiers::default();

    // A click inside slice 3 opens its settings and changes nothing.
    cx.simulate_click(at(0.6), plain);
    editor.update(cx, |editor, _| {
        assert_eq!((editor.slicer.selected, editor.tab), (2, 1));
    });
    assert_eq!(starts(channel, cx), [0, 12_000, 24_000, 36_000]);

    cx.simulate_mouse_down(at(0.5), MouseButton::Left, plain);
    cx.simulate_mouse_move(at(0.6), MouseButton::Left, plain);
    cx.simulate_mouse_up(at(0.6), MouseButton::Left, plain);
    let moved = starts(channel, cx);
    near(moved[2], 28_800);

    // A drag stops at the next marker.
    cx.simulate_mouse_down(at(0.6), MouseButton::Left, plain);
    cx.simulate_mouse_move(at(0.9), MouseButton::Left, plain);
    cx.simulate_mouse_up(at(0.9), MouseButton::Left, plain);
    assert_eq!(starts(channel, cx)[2], 35_999);

    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at(0.1),
        modifiers: plain,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(at(0.1), MouseButton::Left, plain);
    let added = starts(channel, cx);
    assert_eq!(added.len(), 5);
    near(added[1], 4_800);

    let alt = Modifiers { alt: true, ..plain };
    cx.simulate_click(at(0.1), alt);
    assert_eq!(starts(channel, cx), [0, 12_000, 35_999, 36_000]);
}

#[gpui::test]
fn a_loop_is_cut_again_and_a_slice_goes_to_the_playlist(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let channel = add_slicer(dir.path(), cx);
    cx.executor().allow_parking();
    let cx = cx.add_empty_window();
    cx.update(|_, cx| {
        crate::presets::cut_loop(channel, SliceMode::Grid { slices: 2 }, cx);
    });
    cx.run_until_parked();
    assert_eq!(starts(channel, cx), [0, 24_000]);
    let clips = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.playlist.clips.clone()
        })
    };
    let before = clips(cx).len();
    cx.update(|_, cx| crate::presets::place_slice(channel, 1, cx));
    cx.run_until_parked();
    let clips = clips(cx);
    assert_eq!(clips.len(), before + 1);
    let ClipSource::Audio { offset_frames, .. } = clips.last().unwrap().source else {
        panic!("not an audio clip");
    };
    let rate = cx.update(|_, cx| AppState::global(cx).engine.read(cx).sample_rate());
    assert_eq!(offset_frames, u64::from(rate / 2));
}
