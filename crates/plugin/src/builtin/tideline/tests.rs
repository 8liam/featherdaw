use super::config::*;
use super::tideline::factory;
use super::view::{self, BandView, Shape, band_id};
use crate::builtin::dynamics_kit::test_signals::{assert_within_cpu_budget, loudest_frame};
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::processor::{ProcessBlock, ProcessSetup};
use crate::registry::{ProcessorFactory, ProcessorInstance};

const FRAMES: usize = 36_000;
/// Frames skipped while filters, dynamics and the linear-phase delay settle.
const SETTLE: usize = 18_000;
/// Accuracy the EQ promises, in dB.
const TOLERANCE: f64 = 0.1;

fn rig(settings: &[(u32, f64)]) -> Rig {
    Rig::with_state(&factory(), settings)
}

fn param(band: usize, param: u32) -> u32 {
    band_id(band, param)
}

/// Steady level of a sine through the rig, in dB against its input.
fn gain_at(rig: &mut Rig, freq: f32, amp: f32) -> f64 {
    rig.reset();
    let input = sine(freq, amp, FRAMES);
    let output = rig.mono(&input);
    assert_finite(&output);
    f64::from(gain_db(&input[SETTLE..], &output[SETTLE..]))
}

/// The bands of the editor's graph for `settings`.
fn drawn(settings: &[(u32, f64)]) -> [BandView; BANDS] {
    let instance = factory().create(&Default::default()).expect("builds");
    let params = instance.controller.params().to_vec();
    view::bands(&|id: ParamId| {
        settings.iter().find(|(set, _)| *set == id.0).map_or_else(
            || {
                params
                    .iter()
                    .find(|param| param.id == id)
                    .map_or(0.0, |param| param.default)
            },
            |(_, value)| *value,
        )
    })
}

/// Squared-off analog bell, the response every bell aims for.
fn analog_bell_db(freq: f64, centre: f64, q: f64, gain_db: f64) -> f64 {
    let amp = 10.0_f64.powf(gain_db / 40.0);
    let x = freq / centre;
    let real = (1.0 - x * x).powi(2);
    let power = (real + (x * amp / q).powi(2)) / (real + (x / (amp * q)).powi(2));
    10.0 * power.log10()
}

/// A static curve with every shape in it.
fn mixed_curve() -> Vec<(u32, f64)> {
    vec![
        (param(0, SHAPE), 3.0),
        (param(0, FREQ), 40.0),
        (param(0, SLOPE), 2.0),
        (param(1, SHAPE), 1.0),
        (param(1, FREQ), 180.0),
        (param(1, GAIN), 5.0),
        (param(2, FREQ), 700.0),
        (param(2, GAIN), -9.0),
        (param(2, Q), 3.0),
        (param(3, SHAPE), 5.0),
        (param(3, FREQ), 1_600.0),
        (param(3, Q), 4.0),
        (param(5, FREQ), 6_000.0),
        (param(5, GAIN), 7.5),
        (param(5, Q), 1.5),
        (param(6, SHAPE), 2.0),
        (param(6, FREQ), 9_000.0),
        (param(6, GAIN), -4.0),
        (param(7, SHAPE), 4.0),
        (param(7, FREQ), 17_000.0),
    ]
}

const PROBES: [f32; 12] = [
    45.0, 90.0, 180.0, 400.0, 700.0, 1_300.0, 2_500.0, 5_000.0, 6_000.0, 9_000.0, 13_000.0,
    18_000.0,
];

#[test]
fn defaults_pass_audio_bit_for_bit() {
    let mut rig = rig(&[]);
    let (left, right) = (noise(0.5, FRAMES, 1), noise(0.5, FRAMES, 2));
    assert_eq!(rig.run(&left, &right), [left, right]);
    assert_eq!(rig.latency(), 0);
}

#[test]
fn the_static_response_matches_the_drawn_curve_in_both_phase_modes() {
    for phase in [0.0, 1.0] {
        let mut settings = mixed_curve();
        let bands = drawn(&settings);
        settings.push((PHASE, phase));
        let mut rig = rig(&settings);
        for freq in PROBES {
            let target = view::response_db(&bands, &[], false, f64::from(freq), 48_000.0);
            let measured = gain_at(&mut rig, freq, 0.1);
            assert!(
                (measured - target).abs() < TOLERANCE,
                "phase {phase}, {freq} Hz: {measured} dB, target {target} dB"
            );
        }
    }
}

#[test]
fn a_bell_matches_its_analog_prototype() {
    for (centre, gain) in [
        (100.0, 12.0),
        (1_000.0, 12.0),
        (1_000.0, -12.0),
        (3_000.0, 6.0),
    ] {
        let mut rig = rig(&[
            (param(3, FREQ), centre),
            (param(3, GAIN), gain),
            (param(3, Q), 2.0),
        ]);
        for ratio in [0.5, 0.8, 1.0, 1.25, 2.0, 4.0] {
            let freq = centre * ratio;
            let target = analog_bell_db(freq, centre, 2.0, gain);
            let measured = gain_at(&mut rig, freq as f32, 0.1);
            assert!(
                (measured - target).abs() < TOLERANCE,
                "{gain} dB at {centre} Hz, {freq} Hz: {measured} dB, target {target} dB"
            );
        }
    }
}

#[test]
fn a_treble_bell_is_not_squeezed_by_nyquist() {
    let settings = [
        (param(6, FREQ), 14_000.0),
        (param(6, GAIN), 12.0),
        (param(6, Q), 1.0),
    ];
    let bands = drawn(&settings);
    for freq in [2_000.0, 5_000.0, 9_000.0, 14_000.0, 18_000.0, 20_000.0] {
        let target = analog_bell_db(freq, 14_000.0, 1.0, 12.0);
        let shown = view::response_db(&bands, &[], false, freq, 48_000.0);
        // A bilinear bell is 5.7 dB low at 20 kHz here.
        assert!((shown - target).abs() < 1.0, "{freq}: {shown}, {target}");
    }
}

#[test]
fn cuts_mirror_boosts_at_every_shape() {
    for shape in [Shape::Bell, Shape::LowShelf, Shape::HighShelf] {
        let at = |gain: f64, freq: f64| {
            let bands = drawn(&[
                (param(0, SHAPE), shape.index() as f64),
                (param(0, FREQ), 11_000.0),
                (param(0, GAIN), gain),
            ]);
            view::response_db(&bands, &[], false, freq, 44_100.0)
        };
        for freq in [100.0, 5_000.0, 11_000.0, 20_000.0] {
            let sum = at(15.0, freq) + at(-15.0, freq);
            assert!(sum.abs() < 1.0e-6, "{shape:?} at {freq} Hz: {sum}");
        }
    }
}

/// A band at 1 kHz that moves above or below -30 dBFS.
fn dynamic(mode: f64, ratio: f64, range: f64) -> Vec<(u32, f64)> {
    vec![
        (param(3, FREQ), 1_000.0),
        (param(3, DYNAMICS), mode),
        (param(3, THRESHOLD), -30.0),
        (param(3, RATIO), ratio),
        (param(3, RANGE), range),
        (param(3, ATTACK), 5.0),
        (param(3, RELEASE), 50.0),
    ]
}

fn amp(level_db: f64) -> f32 {
    10.0_f64.powf(level_db / 20.0) as f32
}

#[test]
fn the_dynamic_gain_tracks_the_threshold() {
    for phase in [0.0, 1.0] {
        let mut settings = dynamic(1.0, 4.0, -24.0);
        settings.push((PHASE, phase));
        let mut rig = rig(&settings);
        for (level, target) in [
            (-50.0, 0.0),
            (-34.0, 0.0),
            (-26.0, -3.0),
            (-18.0, -9.0),
            (-10.0, -15.0),
        ] {
            let measured = gain_at(&mut rig, 1_000.0, amp(level));
            assert!(
                (measured - target).abs() < TOLERANCE,
                "phase {phase}, {level} dBFS: {measured} dB, target {target} dB"
            );
        }
    }
    // The threshold moves the result by as much as it moves itself.
    let mut settings = dynamic(1.0, 4.0, -24.0);
    settings[2].1 = -22.0;
    let measured = gain_at(&mut rig(&settings), 1_000.0, amp(-10.0));
    assert!((measured + 9.0).abs() < TOLERANCE, "{measured}");
}

#[test]
fn the_range_limits_and_steers_the_dynamics() {
    let above = |range| gain_at(&mut rig(&dynamic(1.0, 10.0, range)), 1_000.0, amp(-6.0));
    assert!((above(-6.0) + 6.0).abs() < TOLERANCE);
    assert!((above(6.0) - 6.0).abs() < TOLERANCE);
    assert!(above(0.0).abs() < TOLERANCE);
}

#[test]
fn below_mode_acts_on_quiet_input_only() {
    let mut rig = rig(&dynamic(2.0, 2.0, 12.0));
    assert!(gain_at(&mut rig, 1_000.0, amp(-20.0)).abs() < TOLERANCE);
    let lifted = gain_at(&mut rig, 1_000.0, amp(-40.0));
    assert!((lifted - 5.0).abs() < TOLERANCE, "{lifted}");
}

#[test]
fn a_band_ignores_loud_notes_outside_its_reach() {
    let mut settings = dynamic(1.0, 10.0, -24.0);
    settings.push((param(3, Q), 4.0));
    let mut rig = rig(&settings);
    let far = gain_at(&mut rig, 60.0, amp(-6.0));
    assert!(far.abs() < 0.01, "{far}");
}

#[test]
fn attack_and_release_take_their_time() {
    let mut settings = dynamic(1.0, 20.0, -12.0);
    settings[5].1 = 20.0;
    settings[6].1 = 200.0;
    let mut rig = rig(&settings);
    let loud = sine(1_000.0, amp(0.0), FRAMES);
    let level = |samples: &[f32], input: &[f32]| gain_db(input, samples);
    let output = rig.mono(&loud);
    // One time constant in, the gain is 63% there, or about -7.6 dB.
    let early = level(&output[912..1_008], &loud[912..1_008]);
    assert!((early + 7.6).abs() < 1.0, "{early}");
    let quiet = sine(1_000.0, amp(-50.0), FRAMES);
    let output = rig.mono(&quiet);
    let late = level(&output[9_552..9_648], &quiet[9_552..9_648]);
    assert!((late + 12.0 * 0.37).abs() < 1.0, "{late}");
}

#[test]
fn a_steady_low_note_is_not_modulated() {
    // With 1 ms attack and 5 ms release a plain peak follower would ripple
    // at twice the pitch and add a third harmonic.
    let mut settings = dynamic(1.0, 4.0, -24.0);
    settings[0].1 = 60.0;
    settings[5].1 = 1.0;
    settings[6].1 = 5.0;
    let output = rig(&settings).mono(&sine(60.0, amp(-10.0), 48_000 * 2));
    let tail = &output[48_000..];
    let harmonic = tone_power(tail, 180.0) / tone_power(tail, 60.0);
    assert!(10.0 * harmonic.log10() < -80.0, "{harmonic:e}");
}

#[test]
fn an_external_key_drives_only_the_bands_that_ask_for_it() {
    let mut settings = dynamic(1.0, 10.0, -12.0);
    settings.push((param(3, KEY), 1.0));
    let mut rig = rig(&settings);
    assert!(rig.processor.sidechain_input());
    let input = sine(1_000.0, amp(-10.0), FRAMES);
    let gain = |output: &[f32]| f64::from(gain_db(&input[SETTLE..], &output[SETTLE..]));
    // Loud input, no key: at rest.
    assert!(gain(&rig.mono(&input)).abs() < TOLERANCE);
    let silent = rig.mono_keyed(&input, &vec![0.0; FRAMES]);
    assert!(gain(&silent).abs() < TOLERANCE);
    let keyed = rig.mono_keyed(&input, &sine(1_000.0, 0.5, FRAMES));
    assert!((gain(&keyed) + 12.0).abs() < TOLERANCE);
    // The same key does nothing to a band on its own input.
    let mut internal = dynamic(1.0, 10.0, -12.0);
    internal[2].1 = -5.0;
    let mut internal = Rig::with_state(&factory(), &internal);
    let kept = internal.mono_keyed(&input, &sine(1_000.0, 1.0, FRAMES));
    assert!(gain(&kept).abs() < TOLERANCE);
}

#[test]
fn a_missing_key_never_opens_a_below_band() {
    let mut settings = dynamic(2.0, 10.0, 12.0);
    settings.push((param(3, KEY), 1.0));
    assert!(gain_at(&mut rig(&settings), 1_000.0, 0.1).abs() < TOLERANCE);
}

#[test]
fn mid_and_side_bands_leave_the_other_part_alone() {
    let tone = sine(1_000.0, 0.2, FRAMES);
    let flipped: Vec<f32> = tone.iter().map(|sample| -sample).collect();
    for phase in [0.0, 1.0] {
        for (channel, mid_gain, side_gain) in [(1.0, 9.0, 0.0), (2.0, 0.0, 9.0), (0.0, 9.0, 9.0)] {
            let mut rig = rig(&[
                (PHASE, phase),
                (param(3, FREQ), 1_000.0),
                (param(3, GAIN), 9.0),
                (param(3, CHANNEL), channel),
            ]);
            let mid = rig.run(&tone, &tone);
            rig.reset();
            let side = rig.run(&tone, &flipped);
            for (output, target) in [(&mid[0], mid_gain), (&side[0], side_gain)] {
                let measured = f64::from(gain_db(&tone[SETTLE..], &output[SETTLE..]));
                assert!(
                    (measured - target).abs() < TOLERANCE,
                    "phase {phase}, channel {channel}: {measured}, target {target}"
                );
            }
        }
    }
}

#[test]
fn a_side_band_is_triggered_by_the_side_alone() {
    let mut settings = dynamic(1.0, 10.0, -12.0);
    settings.push((param(3, CHANNEL), 2.0));
    let mut rig = rig(&settings);
    let tone = sine(1_000.0, 0.5, FRAMES);
    let output = rig.mono(&tone);
    assert!(gain_db(&tone[SETTLE..], &output[SETTLE..]).abs() < 0.01);
    let flipped: Vec<f32> = tone.iter().map(|sample| -sample).collect();
    let [left, _] = rig.run(&tone, &flipped);
    assert!((gain_db(&tone[SETTLE..], &left[SETTLE..]) + 12.0).abs() < 0.1);
}

#[test]
fn the_linear_phase_path_is_symmetric_and_reports_its_latency() {
    let mut settings = mixed_curve();
    settings.push((PHASE, 1.0));
    let mut rig = rig(&settings);
    let latency = rig.latency() as usize;
    assert_eq!(latency, LINEAR_TAPS / 2 + LINEAR_HOP);
    let output = rig.mono(&impulse(100, 100 + latency * 2));
    let centre = 100 + latency;
    assert_eq!(loudest_frame(&output), centre);
    for offset in 1..LINEAR_TAPS / 2 {
        let (before, after) = (output[centre - offset], output[centre + offset]);
        assert!(
            (before - after).abs() < 1.0e-5,
            "{offset}: {before} {after}"
        );
    }
}

#[test]
fn the_linear_phase_path_is_transparent_at_rest() {
    let mut rig = rig(&[(PHASE, 1.0)]);
    let input = noise(0.5, FRAMES, 5);
    let output = rig.mono(&input);
    let latency = rig.latency() as usize;
    let error = input
        .iter()
        .zip(&output[latency..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(error < 1.0e-5, "{error}");
}

/// Every band dynamic, at an extreme.
fn everything(phase: f64) -> Vec<(u32, f64)> {
    let mut settings = vec![(PHASE, phase)];
    for band in 0..BANDS {
        settings.extend([
            (param(band, GAIN), 6.0),
            (param(band, Q), 20.0),
            (param(band, DYNAMICS), 1.0),
            (param(band, THRESHOLD), -80.0),
            (param(band, ATTACK), 0.1),
            (param(band, RELEASE), 5.0),
            (param(band, RANGE), -24.0),
        ]);
    }
    settings
}

#[test]
fn output_is_finite_and_never_denormal_while_it_decays() {
    for phase in [0.0, 1.0] {
        let mut rig = rig(&everything(phase));
        let mut input = noise(1.0, 4_800, 7);
        input.resize(48_000 * 4, 0.0);
        input.extend(vec![f32::MIN_POSITIVE / 4.0; 4_800]);
        for sample in rig.mono(&input) {
            assert!(sample.is_finite());
            assert!(sample == 0.0 || sample.is_normal(), "{sample:e}");
        }
    }
}

#[test]
fn moving_every_control_live_stays_bounded() {
    let settings = everything(0.0);
    let mut rig = rig(&settings);
    let input = noise(0.5, 128, 3);
    for step in 0..400_u32 {
        let band = step as usize % BANDS;
        let share = f64::from(step * 37 % 101) / 100.0;
        rig.change(param(band, FREQ), 20.0 * 1_000.0_f64.powf(share));
        rig.change(param(band, GAIN), -24.0 + 48.0 * share);
        rig.change(param(band, Q), 0.1 + 5.0 * share);
        rig.change(param(band, SHAPE), f64::from(step % 6));
        rig.change(param(band, CHANNEL), f64::from(step % 3));
        rig.change(param(band, ON), f64::from(u8::from(step % 5 != 0)));
        if step % 100 == 99 {
            rig.change(PHASE, f64::from(step / 100 % 2));
        }
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < 1.0e4, "step {step}: {}", peak(&output));
    }
}

#[test]
fn a_gain_change_glides_without_a_click() {
    let mut rig = rig(&[(param(3, FREQ), 200.0)]);
    let input = sine(200.0, 0.25, 9_600);
    let before = rig.mono(&input);
    rig.change(param(3, GAIN), 12.0);
    let after = rig.mono(&input);
    let steepest = |samples: &[f32]| {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    };
    // 12 dB louder is four times as steep; a jump would be far steeper.
    assert!(steepest(&after) < steepest(&before) * 4.3);
}

fn play(instance: &mut ProcessorInstance, input: &[f32]) {
    instance.processor.prepare(&ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    for block in input.chunks(BLOCK) {
        instance.processor.process(&mut ProcessBlock {
            frames: block.len(),
            inputs: [block, block],
            outputs: [&mut left[..block.len()], &mut right[..block.len()]],
            sidechain: None,
            events: &[],
            transport: Default::default(),
        });
    }
}

#[test]
fn the_editor_sees_both_spectra_and_every_band_move() {
    let mut instance = factory().create(&Default::default()).expect("builds");
    for (id, value) in dynamic(1.0, 10.0, -12.0) {
        instance.processor.set_param(ParamId(id), value);
    }
    play(&mut instance, &sine(1_000.0, 0.5, FRAMES));
    let shown = instance.controller.equalizer().expect("is an equaliser");
    assert_eq!(shown.sample_rate, SAMPLE_RATE as f32);
    assert_eq!(shown.band_gains.len(), BANDS);
    assert!((shown.band_gains[3] + 12.0).abs() < 0.1);
    assert_eq!(shown.band_gains[2], 0.0);
    let top = |points: &[[f32; 2]]| points.iter().map(|[_, y]| *y).fold(0.0, f32::max);
    // The graph spans 90 dB, so 12 dB is 0.133 of it.
    let fall = top(&shown.before) - top(&shown.after);
    assert!((fall - 12.0 / 90.0).abs() < 0.01, "{fall}");
}

#[test]
fn graph_positions_round_trip() {
    for freq in [20.0, 440.0, 20_000.0] {
        assert!((view::x_to_freq(view::freq_to_x(freq)) / freq - 1.0).abs() < 1.0e-9);
    }
    for gain in [-24.0, 0.0, 13.5] {
        assert!((view::y_to_gain(view::gain_to_y(gain)) - gain).abs() < 1.0e-9);
    }
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn eight_dynamic_bands_fit_the_cpu_budget() {
    for phase in [0.0, 1.0] {
        assert_within_cpu_budget(&mut rig(&everything(phase)));
    }
}
