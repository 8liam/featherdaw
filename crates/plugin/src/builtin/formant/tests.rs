use super::config::*;
use super::formant::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;
/// Fundamental of the test vowel.
const ROOT: f64 = 100.0;
/// The test vowel's formants: centre in Hz, height and width in octaves.
const VOWEL: [(f64, f64, f64); 2] = [(600.0, 1.0, 0.4), (1_800.0, 0.6, 0.3)];
/// Bands in which each formant's peak is looked for, in Hz.
const BANDS: [(f64, f64); 2] = [(300.0, 1_200.0), (1_300.0, 3_600.0)];

/// Harmonics of `fundamental` up to 5 kHz, shaped by the test vowel's
/// formants over a faint floor.
fn vowel(fundamental: f64, frames: usize) -> Vec<f32> {
    let harmonics = (5_000.0 / fundamental) as usize;
    (0..frames)
        .map(|frame| {
            let time = frame as f64 / f64::from(SAMPLE_RATE);
            (1..=harmonics)
                .map(|harmonic| {
                    let freq = fundamental * harmonic as f64;
                    let shape = VOWEL
                        .iter()
                        .map(|(centre, height, width)| {
                            let octaves = (freq / centre).log2() / width;
                            height * (-octaves * octaves).exp()
                        })
                        .sum::<f64>()
                        + 0.03;
                    0.05 * shape * (std::f64::consts::TAU * freq * time).sin()
                })
                .sum::<f64>() as f32
        })
        .collect()
}

/// Octaves either side of the loudest harmonic that the peak fit uses.
const FIT_OCTAVES: f64 = 0.45;

/// Where the envelope of `samples` peaks inside `band`, in Hz, read off the
/// harmonics of `fundamental`: the vertex of a least-squares parabola
/// through the log levels of the harmonics within `FIT_OCTAVES` of the
/// loudest, over log frequency.
fn formant_peak(samples: &[f32], fundamental: f64, band: (f64, f64)) -> f64 {
    let level = |harmonic: usize| tone_power(samples, fundamental * harmonic as f64).ln();
    let at = |harmonic: usize| (fundamental * harmonic as f64).log2();
    let first = (band.0 / fundamental).ceil() as usize;
    let last = (band.1 / fundamental).floor() as usize;
    let loudest = (first..=last)
        .max_by(|a, b| level(*a).total_cmp(&level(*b)))
        .expect("harmonics in the band");
    let centre = at(loudest);
    let points: Vec<(f64, f64)> = (1..=last * 2)
        .filter(|harmonic| (at(*harmonic) - centre).abs() <= FIT_OCTAVES)
        .map(|harmonic| (at(harmonic) - centre, level(harmonic)))
        .collect();
    // Normal equations of y = a + b x + c x^2.
    let sum = |f: &dyn Fn(f64, f64) -> f64| points.iter().map(|(x, y)| f(*x, *y)).sum::<f64>();
    let n = points.len() as f64;
    let (sx, sx2, sx3, sx4) = (
        sum(&|x, _| x),
        sum(&|x, _| x * x),
        sum(&|x, _| x.powi(3)),
        sum(&|x, _| x.powi(4)),
    );
    let (sy, sxy, sx2y) = (sum(&|_, y| y), sum(&|x, y| x * y), sum(&|x, y| x * x * y));
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let base = [[n, sx, sx2], [sx, sx2, sx3], [sx2, sx3, sx4]];
    let det = det3(base);
    let b = det3([[n, sy, sx2], [sx, sxy, sx3], [sx2, sx2y, sx4]]) / det;
    let c = det3([[n, sx, sy], [sx, sx2, sxy], [sx2, sx3, sx2y]]) / det;
    let vertex = if c < 0.0 { -b / (2.0 * c) } else { 0.0 };
    (centre + vertex.clamp(-FIT_OCTAVES, FIT_OCTAVES)).exp2()
}

fn rig(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

/// The settled second half of `input` run through `params`.
fn tail(params: &[(u32, f64)], input: &[f32]) -> Vec<f32> {
    let output = rig(params).mono(input);
    output[output.len() / 2..].to_vec()
}

fn cents(got: f64, want: f64) -> f64 {
    1_200.0 * (got / want).log2()
}

#[test]
fn defaults_pass_the_input_after_the_latency() {
    let mut rig = rig(&[]);
    let latency = rig.latency() as usize;
    // Half a 40 ms window plus a 2048-frame warp.
    assert_eq!(latency, SECOND * 40 / 1_000 / 2 + 2_048);
    let input = noise(0.5, 16_000, 3);
    let output = rig.mono(&input);
    assert!(output[..latency].iter().all(|sample| sample.abs() < 1.0e-5));
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-4);
    }
}

#[test]
fn low_latency_mode_reports_its_shorter_latency() {
    let rig = rig(&[(MODE, LOW_LATENCY as f64)]);
    let latency = rig.latency() as usize;
    assert_eq!(latency, SECOND * 8 / 1_000 / 2 + 512);
    assert!(latency < SECOND * 15 / 1_000, "{latency} frames");
}

#[test]
fn an_impulse_comes_out_at_the_reported_latency() {
    for mode in [QUALITY, LOW_LATENCY] {
        for formant in [0.0, 6.0, -6.0] {
            let mut rig = rig(&[(MODE, mode as f64), (FORMANT, formant)]);
            let latency = rig.latency() as usize;
            let output = rig.mono(&impulse(1_000, 12_000));
            let loudest = output
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map(|(index, _)| index)
                .unwrap_or(0);
            assert_eq!(loudest, 1_000 + latency, "mode {mode}, formant {formant}");
        }
    }
}

#[test]
fn formant_shift_moves_the_peaks_by_the_ratio() {
    let input = vowel(ROOT, SECOND);
    let source = &input[SECOND / 2..];
    for semitones in [5.0, -5.0, 9.0] {
        let output = tail(&[(FORMANT, semitones)], &input);
        let want = (semitones / 12.0_f64).exp2();
        for band in BANDS {
            let before = formant_peak(source, ROOT, band);
            let shifted = (band.0 * want, band.1 * want);
            let after = formant_peak(&output, ROOT, shifted);
            let moved = after / before;
            assert!(
                (moved / want - 1.0).abs() < 0.05,
                "{semitones} st: {before:.0} Hz to {after:.0} Hz, ratio {moved:.3} vs {want:.3}"
            );
        }
    }
}

#[test]
fn low_latency_formant_shift_still_moves_the_peaks() {
    let input = vowel(ROOT, SECOND);
    let source = &input[SECOND / 2..];
    let semitones = 5.0;
    let want = (semitones / 12.0_f64).exp2();
    let output = tail(&[(FORMANT, semitones), (MODE, LOW_LATENCY as f64)], &input);
    let band = BANDS[1];
    let before = formant_peak(source, ROOT, band);
    let after = formant_peak(&output, ROOT, (band.0 * want, band.1 * want));
    assert!(
        (after / before / want - 1.0).abs() < 0.1,
        "{before:.0} Hz to {after:.0} Hz"
    );
}

#[test]
fn a_high_voice_moves_its_formants_and_keeps_its_harmonics() {
    let root = 260.0;
    let input = vowel(root, SECOND);
    let source = &input[SECOND / 2..];
    let semitones = 5.0;
    let want = (semitones / 12.0_f64).exp2();
    let output = tail(&[(FORMANT, semitones)], &input);
    let band = BANDS[1];
    let before = formant_peak(source, root, band);
    let after = formant_peak(&output, root, (band.0 * want, band.1 * want));
    assert!(
        (after / before / want - 1.0).abs() < 0.08,
        "{before:.0} Hz to {after:.0} Hz"
    );
    for harmonic in [2.0, 7.0, 9.0] {
        let got = peak_frequency(&output, root * harmonic, 50);
        assert!(cents(got, root * harmonic).abs() < 5.0, "{got:.2} Hz");
    }
    // Harmonics do not leak into the envelope and ring between them.
    let on = tone_power(&output, root * 7.0);
    assert!(on > tone_power(&output, root * 7.5) * 100.0);
}

#[test]
fn the_pitch_stays_within_five_cents_when_only_the_formants_move() {
    let input = vowel(ROOT, SECOND);
    for mode in [QUALITY, LOW_LATENCY] {
        for semitones in [-12.0, 7.0, 12.0] {
            let output = tail(&[(FORMANT, semitones), (MODE, mode as f64)], &input);
            for harmonic in [4.0, 6.0, 8.0, 18.0] {
                let want = ROOT * harmonic;
                let got = peak_frequency(&output, want, 50);
                assert!(
                    cents(got, want).abs() < 5.0,
                    "mode {mode}, {semitones} st: harmonic {harmonic} at {got:.2} Hz"
                );
            }
            // Nothing new grows between the harmonics.
            let between = tone_power(&output, ROOT * 6.5);
            let on = tone_power(&output, ROOT * 6.0);
            // 20 dB clear in Quality, 15 dB in Low latency's short frames.
            let clear = if mode == QUALITY { 100.0 } else { 30.0 };
            assert!(
                on > between * clear,
                "mode {mode}, {semitones} st: {on:e} vs {between:e}"
            );
        }
    }
}

#[test]
fn pitch_moves_the_harmonics_and_keeps_the_formants() {
    let input = vowel(ROOT, SECOND);
    let source = &input[SECOND / 2..];
    let output = tail(&[(PITCH, 7.0)], &input);
    let fundamental = ROOT * (7.0 / 12.0_f64).exp2();
    let got = peak_frequency(&output, fundamental * 4.0, 50);
    assert!(cents(got, fundamental * 4.0).abs() < 10.0, "{got:.2} Hz");
    for band in BANDS {
        let before = formant_peak(source, ROOT, band);
        let after = formant_peak(&output, fundamental, band);
        assert!(
            (after / before - 1.0).abs() < 0.08,
            "{before:.0} Hz to {after:.0} Hz"
        );
    }
}

#[test]
fn throat_lowers_the_first_formant_and_spares_the_second() {
    let input = vowel(ROOT, SECOND);
    let source = &input[SECOND / 2..];
    let output = tail(&[(THROAT, 1.0)], &input);
    let first = formant_peak(&output, ROOT, (250.0, 900.0)) / formant_peak(source, ROOT, BANDS[0]);
    let second = formant_peak(&output, ROOT, BANDS[1]) / formant_peak(source, ROOT, BANDS[1]);
    assert!(first < 0.9, "first formant ratio {first:.3}");
    assert!(
        (second - 1.0).abs() < 0.05,
        "second formant ratio {second:.3}"
    );
}

#[test]
fn character_moves_the_formants_and_the_pitch_together() {
    let input = vowel(ROOT, SECOND);
    let source = &input[SECOND / 2..];
    let output = tail(&[(CHARACTER, 1.0)], &input);
    let fundamental = ROOT * (CHARACTER_PITCH_SEMITONES / 12.0).exp2();
    let got = peak_frequency(&output, fundamental * 4.0, 50);
    assert!(cents(got, fundamental * 4.0).abs() < 10.0, "{got:.2} Hz");
    let want = (CHARACTER_FORMANT_SEMITONES / 12.0).exp2();
    let band = BANDS[1];
    let before = formant_peak(source, ROOT, band);
    let after = formant_peak(&output, fundamental, (band.0 * want, band.1 * want));
    assert!(
        (after / before / want - 1.0).abs() < 0.08,
        "{before:.0} Hz to {after:.0} Hz"
    );
}

#[test]
fn the_dry_path_lines_up_with_the_latency() {
    for mode in [QUALITY, LOW_LATENCY] {
        let mut rig = rig(&[(PITCH, 5.0), (MIX, 0.0), (MODE, mode as f64)]);
        let latency = rig.latency() as usize;
        let input = noise(0.5, 8_000, 4);
        let output = rig.mono(&input);
        for (want, got) in input.iter().zip(&output[latency..]) {
            assert!((want - got).abs() < 1.0e-6);
        }
    }
}

#[test]
fn silence_in_is_silence_out() {
    let silence = vec![0.0; SECOND / 2];
    for mode in [QUALITY, LOW_LATENCY] {
        let output = rig(&[
            (FORMANT, 7.0),
            (PITCH, -5.0),
            (THROAT, 0.8),
            (CHARACTER, -0.5),
            (MODE, mode as f64),
        ])
        .mono(&silence);
        assert!(output.iter().all(|sample| *sample == 0.0), "mode {mode}");
    }
}

#[test]
fn extremes_stay_finite_and_decay_without_subnormals() {
    let mut input = noise(0.8, SECOND / 4, 5);
    input.extend(vec![0.0; SECOND / 2]);
    for mode in [QUALITY, LOW_LATENCY] {
        for (formant, pitch, throat, character) in
            [(12.0, 12.0, 1.0, 1.0), (-12.0, -12.0, -1.0, -1.0)]
        {
            let output = rig(&[
                (FORMANT, formant),
                (PITCH, pitch),
                (THROAT, throat),
                (CHARACTER, character),
                (MODE, mode as f64),
            ])
            .mono(&input);
            assert_finite(&output);
            assert_no_subnormals(&output);
            assert!(peak(&output) < 4.0, "peak {}", peak(&output));
            let end = &output[output.len() - SECOND / 8..];
            assert!(end.iter().all(|sample| *sample == 0.0), "mode {mode}");
        }
    }
}

#[test]
fn switching_modes_moves_the_latency_and_stays_finite() {
    let mut rig = rig(&[(FORMANT, 4.0)]);
    let quality = rig.latency();
    let first = rig.mono(&noise(0.5, 4_096, 6));
    rig.change(MODE, LOW_LATENCY as f64);
    assert!(rig.latency() < quality);
    let second = rig.mono(&noise(0.5, 4_096, 7));
    rig.change(MODE, QUALITY as f64);
    assert_eq!(rig.latency(), quality);
    assert_finite(&first);
    assert_finite(&second);
}
