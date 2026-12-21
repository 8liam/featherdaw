use super::config::*;
use super::deesser::factory;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 24_000;
/// Frames skipped at the start while the follower settles.
const SETTLE: usize = 2_400;

fn deessed(params: &[(u32, f64)], input: &[f32]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    let output = rig.mono(input);
    assert_finite(&output);
    output
}

#[test]
fn a_7_khz_burst_is_turned_down() {
    let input = sine(7_000.0, 0.5, FRAMES);
    let output = deessed(&[], &input);
    let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
    // Range is 8 dB and the burst sits far over the threshold. Just above
    // the split the low band's phase adds a few dB more.
    assert!(change < -5.0, "{change}");
    assert!(change > -RANGE_DEFAULT as f32 - 4.0, "{change}");
}

#[test]
fn a_200_hz_tone_is_left_alone() {
    let input = sine(200.0, 0.5, FRAMES);
    for mode in [MODE_SPLIT, MODE_WIDE] {
        let output = deessed(&[(MODE, mode as f64)], &input);
        let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
        assert!(change.abs() < 0.1, "mode {mode}: {change}");
    }
}

#[test]
fn split_mode_keeps_the_body_under_an_s() {
    let body = sine(200.0, 0.3, FRAMES);
    let hiss = sine(8_000.0, 0.3, FRAMES);
    let input: Vec<f32> = body.iter().zip(&hiss).map(|(b, h)| b + h).collect();
    let split = deessed(&[], &input);
    let wide = deessed(&[(MODE, MODE_WIDE as f64)], &input);
    let body_kept =
        |out: &[f32]| tone_power(&out[SETTLE..], 200.0) / tone_power(&body[SETTLE..], 200.0);
    assert!(body_kept(&split) > 0.95, "{}", body_kept(&split));
    assert!(body_kept(&wide) < 0.5, "{}", body_kept(&wide));
}

#[test]
fn listen_plays_only_the_sibilant_band() {
    let input: Vec<f32> = sine(200.0, 0.5, FRAMES)
        .iter()
        .zip(sine(9_000.0, 0.1, FRAMES))
        .map(|(low, high)| low + high)
        .collect();
    let output = deessed(&[(LISTEN, 1.0)], &input);
    let tail = &output[SETTLE..];
    assert!(tone_power(tail, 200.0) < tone_power(tail, 9_000.0) * 1.0e-3);
}

#[test]
fn the_meter_reports_the_reduction_and_there_is_no_latency() {
    use crate::processor::{ProcessBlock, ProcessSetup, Processor, TransportInfo};
    use crate::registry::ProcessorFactory;
    use crate::state::ProcessorState;
    assert_eq!(Rig::new(&factory()).latency(), 0);
    let mut instance = factory()
        .create(&ProcessorState::default())
        .expect("builds");
    instance.processor.prepare(&ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let burst = sine(7_000.0, 0.5, BLOCK);
    let (mut left, mut right) = (vec![0.0_f32; BLOCK], vec![0.0_f32; BLOCK]);
    for _ in 0..40 {
        let mut block = ProcessBlock {
            frames: BLOCK,
            inputs: [&burst, &burst],
            outputs: [&mut left, &mut right],
            events: &[],
            transport: TransportInfo::default(),
            sidechain: None,
        };
        Processor::process(instance.processor.as_mut(), &mut block);
    }
    let reading = instance.controller.meters().expect("metered");
    assert!(reading.reduction_db > 6.0, "{reading:?}");
}

#[test]
fn silence_stays_silent() {
    let output = deessed(&[(THRESHOLD, THRESHOLD_RANGE.0)], &vec![0.0; FRAMES]);
    assert!(output.iter().all(|s| *s == 0.0));
}

#[test]
fn fits_the_cpu_budget() {
    assert_within_cpu_budget(&mut Rig::new(&factory()));
}

#[test]
fn ships_three_or_more_presets() {
    assert!(preset_count(&factory()) >= 3);
}
