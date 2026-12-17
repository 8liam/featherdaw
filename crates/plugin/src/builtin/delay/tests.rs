use super::config::*;
use super::delay::Delay;
use crate::param::ParamId;
use crate::processor::{Event, EventKind, ProcessBlock, ProcessSetup, Processor, TransportInfo};

const RATE: u32 = 1_000;
const FRAMES: usize = 64;

fn delay() -> Delay {
    delay_with_mix(0.5)
}

fn delay_with_mix(mix: f64) -> Delay {
    let mut delay = Delay::new();
    delay.set_param(ParamId(TIME), 10.0);
    delay.set_param(ParamId(FEEDBACK), 0.5);
    delay.set_param(ParamId(MIX), mix);
    delay.prepare(&ProcessSetup {
        sample_rate: RATE,
        max_block_frames: FRAMES,
    });
    delay
}

fn process(delay: &mut Delay, input: &[f32], events: &[Event]) -> Vec<f32> {
    let mut left = vec![0.0; input.len()];
    let mut right = vec![0.0; input.len()];
    let mut block = ProcessBlock {
        frames: input.len(),
        inputs: [input, input],
        outputs: [&mut left, &mut right],
        sidechain: None,
        events,
        transport: Default::default(),
    };
    delay.process(&mut block);
    assert_eq!(left, right);
    left
}

#[test]
fn an_impulse_repeats_at_the_delay_time_with_feedback() {
    let mut delay = delay();
    let mut impulse = vec![0.0; FRAMES];
    impulse[0] = 1.0;
    let out = process(&mut delay, &impulse, &[]);
    // 10 ms at 1 kHz is 10 frames.
    assert_eq!(out[0], 0.5);
    assert_eq!(out[10], 0.5);
    assert_eq!(out[20], 0.25);
    assert!(out[1..10].iter().all(|sample| *sample == 0.0));
}

#[test]
fn zero_mix_passes_the_input() {
    let mut delay = delay_with_mix(0.0);
    let input: Vec<f32> = (0..FRAMES).map(|frame| frame as f32).collect();
    assert_eq!(process(&mut delay, &input, &[]), input);
}

#[test]
fn a_mix_change_ramps_to_the_dry_signal() {
    let mut delay = delay();
    let input: Vec<f32> = (0..FRAMES).map(|frame| frame as f32).collect();
    let mix = Event {
        offset: 0,
        kind: EventKind::Param {
            id: ParamId(MIX),
            value: 0.0,
        },
    };
    let out = process(&mut delay, &input, &[mix]);
    // The ramp is 10 ms, 10 frames at 1 kHz. The echo starts at frame 10.
    let ramp = 10;
    assert_ne!(out[..ramp], input[..ramp]);
    assert_eq!(out[ramp..], input[ramp..]);
}

#[test]
fn an_unprepared_delay_passes_the_input() {
    let mut delay = Delay::new();
    let input = vec![0.25; FRAMES];
    assert_eq!(process(&mut delay, &input, &[]), input);
}

/// Renders a stereo input at a tempo and returns both channels.
fn process_stereo(
    delay: &mut Delay,
    left: &[f32],
    right: &[f32],
    tempo: f64,
) -> (Vec<f32>, Vec<f32>) {
    let mut out_left = vec![0.0; left.len()];
    let mut out_right = vec![0.0; left.len()];
    let mut block = ProcessBlock {
        frames: left.len(),
        inputs: [left, right],
        outputs: [&mut out_left, &mut out_right],
        sidechain: None,
        events: &[],
        transport: TransportInfo {
            tempo,
            ..TransportInfo::default()
        },
    };
    delay.process(&mut block);
    (out_left, out_right)
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut signal = vec![0.0; frames];
    signal[0] = 1.0;
    signal
}

#[test]
fn a_synced_delay_follows_the_tempo() {
    let mut delay = delay();
    delay.set_param(ParamId(SYNC), 3.0);
    let input = impulse(1_000);
    // 120 bpm: a beat is 500 ms, an eighth note 250 ms, 250 frames at 1 kHz.
    let (left, _) = process_stereo(&mut delay, &input, &input, 120.0);
    assert_eq!(left[250], 0.5);
    assert!(left[1..250].iter().all(|sample| *sample == 0.0));
    // At 60 bpm the same setting doubles.
    delay.reset();
    let (left, _) = process_stereo(&mut delay, &input, &input, 60.0);
    assert_eq!(left[500], 0.5);
    assert_eq!(left[250], 0.0);
}

#[test]
fn a_synced_delay_without_a_tempo_uses_the_free_time() {
    let mut delay = delay();
    delay.set_param(ParamId(SYNC), 3.0);
    let input = impulse(100);
    let (left, _) = process_stereo(&mut delay, &input, &input, 0.0);
    assert_eq!(left[10], 0.5);
}

#[test]
fn ping_pong_bounces_the_echo_between_sides() {
    let mut delay = delay();
    delay.set_param(ParamId(PING_PONG), 1.0);
    let input = impulse(FRAMES);
    let (left, right) = process_stereo(&mut delay, &input, &input, 0.0);
    // Left first, then right at twice the time, then left again.
    assert_eq!(left[10], 0.5);
    assert_eq!(right[10], 0.0);
    assert_eq!(right[20], 0.25);
    assert_eq!(left[20], 0.0);
    assert_eq!(left[30], 0.125);
}

#[test]
fn the_feedback_low_pass_dulls_the_repeats() {
    let input = impulse(FRAMES);
    let mut open = delay();
    let (open_left, _) = process_stereo(&mut open, &input, &input, 0.0);
    let mut dull = delay();
    dull.set_param(ParamId(FEEDBACK_LOW_PASS), 200.0);
    let (dull_left, _) = process_stereo(&mut dull, &input, &input, 0.0);
    // The first echo is clean; the second has been smeared by the filter.
    assert_eq!(dull_left[10], open_left[10]);
    assert!(dull_left[20] < open_left[20] * 0.9);
    assert!(dull_left[21] > 0.0);
}

#[test]
fn the_feedback_high_pass_stops_low_content_building_up() {
    let input = vec![1.0; 600];
    let mut plain = delay();
    let (plain_left, _) = process_stereo(&mut plain, &input, &input, 0.0);
    let mut cut = delay();
    cut.set_param(ParamId(FEEDBACK_HIGH_PASS), 500.0);
    let (cut_left, _) = process_stereo(&mut cut, &input, &input, 0.0);
    // Constant input piles up to 1/(1-0.5) in the loop without the filter.
    assert!(plain_left[599] > 1.4);
    assert!(cut_left[599] < 1.1);
}

#[test]
fn new_params_default_to_the_old_behaviour() {
    let input = impulse(FRAMES);
    let mut delay = delay();
    let (left, right) = process_stereo(&mut delay, &input, &input, 140.0);
    assert_eq!(left, right);
    assert_eq!(left[10], 0.5);
}

#[test]
fn stereo_offset_delays_the_right_echo() {
    let mut delay = delay();
    delay.set_param(ParamId(SPREAD), 0.5);
    delay.reset();
    let input = impulse(FRAMES);
    let (left, right) = process_stereo(&mut delay, &input, &input, 0.0);
    assert_eq!(left[10], 0.5);
    assert_eq!(right[10], 0.0);
    assert_eq!(right[15], 0.5);
}

#[test]
fn feedback_resonance_rings_at_the_filter_cutoff() {
    let input = impulse(400);
    let mut plain = delay();
    plain.set_param(ParamId(FEEDBACK_LOW_PASS), 100.0);
    plain.reset();
    let (plain_left, _) = process_stereo(&mut plain, &input, &input, 0.0);
    let mut resonant = delay();
    resonant.set_param(ParamId(FEEDBACK_LOW_PASS), 100.0);
    resonant.set_param(ParamId(FEEDBACK_RESONANCE), 1.0);
    resonant.reset();
    let (resonant_left, _) = process_stereo(&mut resonant, &input, &input, 0.0);
    assert!(resonant_left.iter().all(|sample| sample.is_finite()));
    // The resonant filter overshoots and rings: it swings negative, which a
    // one-pole low-pass of an impulse never does.
    assert!(plain_left.iter().all(|sample| *sample >= 0.0));
    assert!(resonant_left.iter().any(|sample| *sample < -0.01));
}

#[test]
fn modulation_moves_the_echo_time() {
    let mut delay = delay();
    delay.set_param(ParamId(FEEDBACK), 0.0);
    delay.set_param(ParamId(MOD_DEPTH), 4.0);
    delay.set_param(ParamId(MOD_RATE), 10.0);
    delay.reset();
    // One impulse every 25 frames: each echo lands at a different offset.
    let mut input = vec![0.0; 1_000];
    for frame in (0..1_000).step_by(25) {
        input[frame] = 1.0;
    }
    let (left, _) = process_stereo(&mut delay, &input, &input, 0.0);
    let positions: Vec<usize> = (0..39)
        .map(|hit| {
            let start = hit * 25 + 1;
            (start..start + 24)
                .max_by(|a, b| left[*a].total_cmp(&left[*b]))
                .unwrap_or(start)
                - hit * 25
        })
        .collect();
    let earliest = positions.iter().min().copied().unwrap_or(0);
    let latest = positions.iter().max().copied().unwrap_or(0);
    assert!(latest - earliest >= 3, "{positions:?}");
}

#[test]
fn diffusion_smears_each_echo() {
    let input = impulse(FRAMES);
    let mut diffuse = delay();
    diffuse.set_param(ParamId(DIFFUSION), 1.0);
    diffuse.reset();
    let (left, _) = process_stereo(&mut diffuse, &input, &input, 0.0);
    // The first echo is the dry line; the second has gone through the
    // all-passes and is spread over many frames.
    assert_eq!(left[10], 0.5);
    let spread = left[21..60]
        .iter()
        .filter(|sample| sample.abs() > 1.0e-3)
        .count();
    assert!(spread > 5, "{spread}");
}

#[test]
fn drive_saturates_the_repeats() {
    let mut input = vec![0.0; FRAMES];
    input[0] = 4.0;
    let mut clean = delay();
    let (clean_left, _) = process_stereo(&mut clean, &input, &input, 0.0);
    let mut driven = delay();
    driven.set_param(ParamId(DRIVE), 12.0);
    driven.reset();
    let (driven_left, _) = process_stereo(&mut driven, &input, &input, 0.0);
    // The first echo is the dry line; the second has been through the drive.
    assert_eq!(driven_left[10], clean_left[10]);
    assert!(driven_left[20] < clean_left[20] * 0.5);
}

#[test]
fn ducking_lowers_the_echoes_under_the_input() {
    let mut delay = delay();
    delay.set_param(ParamId(FEEDBACK), 0.9);
    delay.set_param(ParamId(DUCKING), 1.0);
    delay.set_param(ParamId(MIX), 1.0);
    delay.reset();
    let mut plain = delay_with_mix(1.0);
    plain.set_param(ParamId(FEEDBACK), 0.9);
    // Loud input for 100 frames, then silence.
    let input: Vec<f32> = (0..1_000)
        .map(|frame| if frame < 100 { 0.5 } else { 0.0 })
        .collect();
    let (ducked, _) = process_stereo(&mut delay, &input, &input, 0.0);
    let (open, _) = process_stereo(&mut plain, &input, &input, 0.0);
    let level = |signal: &[f32]| signal.iter().map(|s| s.abs()).sum::<f32>();
    assert!(level(&ducked[20..100]) < level(&open[20..100]) * 0.2);
    // Once the input stops the echoes come back.
    assert!(level(&ducked[900..]) > level(&open[900..]) * 0.5);
}

/// A delay at 48 kHz with full wet, `time` ms and `feedback`, and `smear`.
fn smear_delay(time: f64, feedback: f64, smear: f64) -> Delay {
    let mut delay = Delay::new();
    delay.set_param(ParamId(TIME), time);
    delay.set_param(ParamId(FEEDBACK), feedback);
    delay.set_param(ParamId(MIX), 1.0);
    delay.set_param(ParamId(SMEAR), smear);
    delay.prepare(&ProcessSetup {
        sample_rate: SMEAR_RATE,
        max_block_frames: 512,
    });
    delay
}

const SMEAR_RATE: u32 = 48_000;
const SMEAR_MS_FRAMES: usize = 48;

fn crest(signal: &[f32]) -> f32 {
    let peak = signal.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    let rms = (signal.iter().map(|s| s * s).sum::<f32>() / signal.len() as f32).sqrt();
    peak / rms.max(1.0e-12)
}

#[test]
fn smear_blurs_the_repeats() {
    let input = impulse(1_200 * SMEAR_MS_FRAMES);
    let repeats = |smear: f64| {
        let mut delay = smear_delay(300.0, 0.7, smear);
        let (left, _) = process_stereo(&mut delay, &input, &input, 0.0);
        left
    };
    let sharp = repeats(0.0);
    let smeared = repeats(1.0);
    // The second and third repeats, each with room to spread.
    for (from, to) in [(550, 850), (850, 1_150)] {
        let window = from * SMEAR_MS_FRAMES..to * SMEAR_MS_FRAMES;
        let sharp = crest(&sharp[window.clone()]);
        let smeared = crest(&smeared[window]);
        assert!(
            smeared < sharp * 0.5,
            "{from} ms: {smeared} against {sharp}"
        );
    }
}

#[test]
fn smear_at_full_feedback_stays_bounded_and_silence_stays_silent() {
    let mut delay = smear_delay(120.0, FEEDBACK_RANGE.1, 1.0);
    let silence = vec![0.0; 4_800];
    let (quiet, _) = process_stereo(&mut delay, &silence, &silence, 0.0);
    assert!(quiet.iter().all(|sample| *sample == 0.0));
    let mut input: Vec<f32> = (0..24_000)
        .map(|frame| (frame as f32 * 0.37).sin() * 0.9)
        .collect();
    input.resize(480_000, 0.0);
    let (left, right) = process_stereo(&mut delay, &input, &input, 0.0);
    for channel in [&left, &right] {
        assert!(channel.iter().all(|sample| sample.is_finite()));
        assert!(channel.iter().all(|sample| sample.abs() < 2.0));
    }
    let level = |signal: &[f32]| signal.iter().map(|s| s * s).sum::<f32>();
    assert!(level(&left[432_000..]) < level(&left[48_000..96_000]));
}
