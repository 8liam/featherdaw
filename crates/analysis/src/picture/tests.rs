#![allow(clippy::unwrap_used, reason = "test")]

use super::config::{MARGIN_LEFT, PLOT_WIDTH, SPECTRUM_HEIGHT, TITLE_HEIGHT, WAVE_HEIGHT};
use super::*;

const RATE: u32 = 44_100;

fn tone(hz: f32, secs: f32) -> Vec<f32> {
    (0..(secs * RATE as f32) as usize)
        .map(|i| (i as f32 / RATE as f32 * hz * std::f32::consts::TAU).sin() * 0.5)
        .collect()
}

fn panel(samples: &[f32]) -> Panel<'_> {
    Panel {
        title: "tone".into(),
        samples,
        sample_rate: RATE,
        start_secs: 0.0,
        bars: Some(BarGrid {
            bar_secs: 1.0,
            first_bar: 1.0,
        }),
        sections: vec![(0.5, "Hook".into())],
    }
}

/// Row of the brightest spectrogram pixel in the column a quarter in.
fn brightest_row(samples: &[f32]) -> usize {
    let picture = draw(&[panel(samples)]).unwrap();
    let x = MARGIN_LEFT + PLOT_WIDTH / 4 + 3;
    let top = TITLE_HEIGHT + WAVE_HEIGHT;
    (0..SPECTRUM_HEIGHT)
        .max_by_key(|row| {
            let at = ((top + row) * picture.width + x) * 3;
            picture.pixels[at..at + 3]
                .iter()
                .map(|v| u32::from(*v))
                .sum::<u32>()
        })
        .unwrap()
}

#[test]
fn higher_tones_draw_higher_up() {
    let (low, high) = (
        brightest_row(&tone(80.0, 2.0)),
        brightest_row(&tone(4_000.0, 2.0)),
    );
    assert!(high + 100 < low, "{high} {low}");
}

#[test]
fn panels_stack_and_encode() {
    let (a, b) = (tone(100.0, 1.0), tone(1_000.0, 8.0));
    let one = draw(&[panel(&a)]).unwrap();
    let two = draw(&[panel(&a), panel(&b)]).unwrap();
    assert_eq!(two.height, one.height * 2);
    let png = encode_png(&two).unwrap();
    assert_eq!(&png[1..4], b"PNG");
}

#[test]
fn empty_audio_still_draws() {
    let picture = draw(&[panel(&[])]).unwrap();
    assert_eq!(picture.pixels.len(), picture.width * picture.height * 3);
}
