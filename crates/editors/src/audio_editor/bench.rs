//! Edit timing on ten minutes of 48 kHz stereo.
//!
//! Run with `cargo test -p studio-editors --release -- --ignored edit_bench --nocapture`.

use std::time::{Duration, Instant};

use gpui::{Entity, TestAppContext, VisualTestContext};
use studio_media::edit::{AudioDoc, FrameRange, save_wav};
use studio_state::AppState;

use super::actions::Action;
use super::config::Target;
use super::types::AudioEditor;

const RATE: usize = 48_000;
const FRAMES: usize = RATE * 600;
/// The selection used by cut and by learning the noise.
const PART: FrameRange = FrameRange::new(RATE * 60, RATE * 61);

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1e3
}

/// Runs one step and prints how long it held the main thread and how long
/// the work took until the new waveform was drawn.
fn time(
    name: &str,
    editor: &Entity<AudioEditor>,
    cx: &mut VisualTestContext,
    step: impl FnOnce(&mut AudioEditor, &mut gpui::Context<AudioEditor>),
) {
    let started = Instant::now();
    editor.update(cx, step);
    let held = started.elapsed();
    cx.run_until_parked();
    println!(
        "{name:<14} main thread {:>9.3} ms, done after {:>8.0} ms",
        ms(held),
        ms(started.elapsed())
    );
}

#[gpui::test]
#[ignore = "timing run, not a check"]
fn edit_bench(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ten minutes.wav");
    let mut seed = 1_u32;
    let plane: Vec<f32> = (0..FRAMES)
        .map(|frame| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 16) as f32 / 65_536.0 - 0.5;
            (frame as f32 * 0.05).sin() * 0.5 + noise * 0.02
        })
        .collect();
    let doc = AudioDoc {
        sample_rate: RATE as u32,
        planes: vec![plane.clone(), plane],
    };
    save_wav(&doc, &path).unwrap();
    drop(doc);

    let (editor, cx) = cx.add_window_view(AudioEditor::new);
    let output = dir.path().join("out.wav");
    time("open", &editor, cx, |editor, cx| {
        editor.load(path, None, cx)
    });
    let whole = [
        ("normalize peak", Action::Normalize(Target::Peak(-1.0))),
        ("normalize LUFS", Action::Normalize(Target::Loudness(-14.0))),
        ("reverse", Action::Reverse),
        ("fade in", Action::FadeIn),
        ("remove DC", Action::RemoveDc),
    ];
    for (name, action) in whole {
        time(name, &editor, cx, |editor, cx| editor.act(action, cx));
    }
    time("undo", &editor, cx, AudioEditor::undo);
    let part = |editor: &mut AudioEditor| editor.selection = Some(PART);
    time("cut 1 s", &editor, cx, |editor, cx| {
        part(editor);
        editor.act(Action::Cut, cx);
    });
    time("learn noise", &editor, cx, |editor, cx| {
        part(editor);
        editor.act(Action::LearnNoise, cx);
    });
    time("reduce noise", &editor, cx, |editor, cx| {
        editor.selection = None;
        editor.act(Action::ReduceNoise, cx);
    });
    time("zoom to 1 s", &editor, cx, |editor, cx| {
        part(editor);
        editor.zoom_selection(cx);
        editor.snap_selection();
    });
    time("save", &editor, cx, |editor, cx| {
        editor.write_to(output, cx);
    });
}
