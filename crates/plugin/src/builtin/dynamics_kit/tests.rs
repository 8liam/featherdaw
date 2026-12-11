use super::config::HALFBAND_ROUND_TRIP;
use super::crossover::BandSplitter;
use super::*;
use crate::builtin::test_support::{SAMPLE_RATE, db, noise, peak, rms, sine};

const RATE: f64 = SAMPLE_RATE as f64;
const FRAMES: usize = 24_000;
const SETTLE: usize = 12_000;
const CROSSOVERS: [f64; MAX_CROSSOVERS] = [120.0, 700.0, 3_000.0, 9_000.0];
const TEST_FREQS: [f32; 12] = [
    40.0, 100.0, 120.0, 150.0, 400.0, 700.0, 1_000.0, 3_000.0, 5_000.0, 9_000.0, 12_000.0, 18_000.0,
];

fn split_sum(bands: usize, input: &[f32]) -> Vec<f32> {
    let mut splitter = BandSplitter::new();
    splitter.configure(bands, &CROSSOVERS, RATE);
    let mut out = [0.0; MAX_BANDS];
    input
        .iter()
        .map(|sample| {
            splitter.split(0, *sample, &mut out);
            out[..bands].iter().sum()
        })
        .collect()
}

#[test]
fn every_band_count_sums_back_flat() {
    for bands in 1..=MAX_BANDS {
        for freq in TEST_FREQS {
            let input = sine(freq, 0.5, FRAMES);
            let output = split_sum(bands, &input);
            let change = db(rms(&output[SETTLE..])) - db(rms(&input[SETTLE..]));
            assert!(
                change.abs() < 0.02,
                "{bands} bands at {freq} Hz: {change} dB"
            );
        }
    }
}

#[test]
fn each_band_holds_its_own_range() {
    let mut splitter = BandSplitter::new();
    splitter.configure(5, &CROSSOVERS, RATE);
    let input = sine(1_500.0, 0.5, FRAMES);
    let mut levels = [0.0_f32; MAX_BANDS];
    let mut out = [0.0; MAX_BANDS];
    for (n, sample) in input.iter().enumerate() {
        splitter.split(0, *sample, &mut out);
        if n >= SETTLE {
            for (level, band) in levels.iter_mut().zip(out) {
                *level = level.max(band.abs());
            }
        }
    }
    // 1.5 kHz lies between the 700 Hz and 3 kHz splits: band 2.
    assert!(levels[2] > 0.4, "{levels:?}");
    assert!(levels[0] < 0.01 && levels[4] < 0.01, "{levels:?}");
}

fn oversampled(factor: Factor, input: &[f32]) -> Vec<f32> {
    let mut oversampler = Oversampler::new();
    input
        .iter()
        .map(|sample| oversampler.process(factor, *sample, |x| x))
        .collect()
}

#[test]
fn oversampling_delays_by_its_reported_latency() {
    for factor in [Factor::One, Factor::Two, Factor::Four] {
        let mut input = vec![0.0; 256];
        input[10] = 1.0;
        let output = oversampled(factor, &input);
        let (at, _) = output
            .iter()
            .enumerate()
            .fold((0, 0.0_f32), |best, (n, s)| {
                if s.abs() > best.1 { (n, s.abs()) } else { best }
            });
        assert_eq!(at, 10 + factor.latency(), "{factor:?}");
    }
    assert_eq!(Factor::Two.latency(), HALFBAND_ROUND_TRIP);
}

#[test]
fn oversampling_passes_the_audio_band_unchanged() {
    for factor in [Factor::Two, Factor::Four] {
        let latency = factor.latency();
        for freq in [100.0, 1_000.0, 8_000.0] {
            let input = sine(freq, 0.5, FRAMES);
            let output = oversampled(factor, &input);
            let drift = (SETTLE..FRAMES)
                .map(|n| (output[n] - input[n - latency]).abs())
                .fold(0.0, f32::max);
            assert!(drift < 2.0e-3, "{factor:?} at {freq} Hz: {drift}");
        }
    }
}

#[test]
fn the_peak_limiter_holds_its_ceiling() {
    let mut limiter = PeakLimiter::default();
    limiter.allocate(480);
    limiter.set_lookahead(72);
    limiter.set_ceiling(0.5);
    limiter.set_release(0.999);
    assert_eq!(limiter.latency(), 72);
    let input = noise(4.0, FRAMES, 7);
    let output: Vec<f32> = input
        .iter()
        .map(|s| limiter.process([*s, -*s])[0])
        .collect();
    assert!(peak(&output) <= 0.5, "{}", peak(&output));
    assert!(peak(&output) > 0.45);
}

#[test]
fn a_neutral_band_engine_only_delays_and_rotates_phase() {
    let mut engine = BandEngine::new();
    engine.allocate(480, RATE);
    engine.configure(4, &CROSSOVERS, RATE);
    engine.set_lookahead(96);
    assert_eq!(engine.latency(), 96);
    let input = sine(440.0, 0.5, FRAMES);
    let output: Vec<f32> = input.iter().map(|s| engine.process([*s, *s])[0]).collect();
    let change = db(rms(&output[SETTLE..])) - db(rms(&input[SETTLE..]));
    assert!(change.abs() < 0.02, "{change}");
}
