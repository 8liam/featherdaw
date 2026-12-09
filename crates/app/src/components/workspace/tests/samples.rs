//! Browser and rack audio through the window, bridge and offline renderer.

use std::path::Path;

use gpui::{Pixels, Point};
use studio_core::{ChannelKind, DEFAULT_SAMPLE_RATE};
use studio_engine::Renderer;

use super::*;

const BLOCK_FRAMES: usize = 512;

fn peak(renderer: &mut Renderer) -> f32 {
    let mut block = [0.0; BLOCK_FRAMES * 2];
    renderer.render(&mut block);
    block.into_iter().map(f32::abs).fold(0.0, f32::max)
}

fn user_sample(folder: &Path) {
    // A foreign sample rate exercises the same resampling used by the browser.
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(folder.join("user-hit.wav"), spec).unwrap();
    for frame in 0..220 {
        let phase = std::f32::consts::TAU * 440.0 * frame as f32 / 44_100.0;
        writer
            .write_sample((phase.sin() * 16_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
}

fn click(cx: &mut VisualTestContext, position: Point<Pixels>) {
    let modifiers = Modifiers::default();
    cx.simulate_mouse_move(position, None, modifiers);
    cx.simulate_click(position, modifiers);
    cx.run_until_parked();
}

fn open_user_folder(cx: &mut VisualTestContext, dir: &Path) {
    let path = dir.join("User Samples");
    std::fs::create_dir(&path).unwrap();
    user_sample(&path);
    cx.update(|_, cx| {
        let library = AppState::global(cx).library.clone();
        library
            .update(cx, |library, cx| library.add_folder(path, cx))
            .unwrap();
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    let root = cx
        .debug_bounds("browser-row-User Samples")
        .unwrap()
        .center();
    click(cx, root);
}

#[gpui::test]
fn browser_click_renders_preview_with_transport_stopped(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut renderer, handle) = Renderer::new(DEFAULT_SAMPLE_RATE, BLOCK_FRAMES);
    let (_, cx) = launch_window(cx, Box::new(handle));
    open_user_folder(cx, dir.path());
    assert_eq!(peak(&mut renderer), 0.0);
    let row = cx
        .debug_bounds("browser-row-user-hit.wav")
        .unwrap()
        .center();
    click(cx, row);
    assert!(peak(&mut renderer) > 0.1);
}

#[gpui::test]
fn sample_swap_and_step_edit_sound_on_the_first_play_block(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut renderer, handle) = Renderer::new(DEFAULT_SAMPLE_RATE, BLOCK_FRAMES);
    let (_, cx) = launch_window(cx, Box::new(handle));
    open_user_folder(cx, dir.path());
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        assert!(matches!(
            project.channels[0].kind,
            ChannelKind::Sampler { sample: None, .. }
        ));
    });

    let row = cx
        .debug_bounds("browser-row-user-hit.wav")
        .unwrap()
        .center();
    click(cx, row);
    assert!(peak(&mut renderer) > 0.1);
    assert_eq!(peak(&mut renderer), 0.0, "the preview has ended");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        assert_eq!(project.channels[0].name, "user-hit");
        assert!(app.samples.read(cx).buffer(project.samples[0].id).is_some());
    });

    let grid = cx.debug_bounds("rack-grid-0").unwrap();
    let step = grid.size.width / 16.0;
    for index in [0.0, 4.0] {
        click(
            cx,
            point(grid.origin.x + (index + 0.5) * step, grid.center().y),
        );
    }
    // Simulate the callback running before the bridge's next scheduled poll.
    cx.simulate_keystrokes("space");
    assert!(
        peak(&mut renderer) > 0.1,
        "the first step should play immediately"
    );
}
