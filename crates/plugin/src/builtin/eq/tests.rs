use super::config::*;
use super::eq::factory;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
/// Samples skipped while the filters settle.
const SETTLE: usize = 12_000;

fn rig() -> Rig {
    Rig::new(&factory())
}

fn band(index: u32, offset: u32) -> u32 {
    index * BAND_STRIDE + offset
}

fn measure(rig: &mut Rig, freq: f32) -> f32 {
    rig.reset();
    let input = sine(freq, 0.25, FRAMES);
    let output = rig.mono(&input);
    assert_finite(&output);
    gain_db(&input[SETTLE..], &output[SETTLE..])
}

#[test]
fn default_settings_are_unity() {
    let mut rig = rig();
    let input = noise(0.5, FRAMES, 1);
    let output = rig.mono(&input);
    assert_finite(&output);
    let diff = gain_db(&input[SETTLE..], &output[SETTLE..]);
    assert!(diff.abs() < 0.01, "default EQ gain {diff} dB");
}

#[test]
fn a_peak_boosts_six_db_at_its_centre() {
    let mut rig = rig();
    rig.set(band(3, FREQ), 1_000.0);
    rig.set(band(3, GAIN), 6.0);
    rig.set(band(3, Q), 1.0);
    let at_centre = measure(&mut rig, 1_000.0);
    assert!((at_centre - 6.0).abs() < 0.5, "centre gain {at_centre} dB");
    let far = measure(&mut rig, 100.0);
    assert!(far.abs() < 0.5, "far gain {far} dB");
}

#[test]
fn shelves_move_their_own_side() {
    let mut rig = rig();
    rig.set(band(1, GAIN), 6.0);
    rig.set(band(5, GAIN), -6.0);
    let low = measure(&mut rig, 30.0);
    let mid = measure(&mut rig, 1_000.0);
    let high = measure(&mut rig, 16_000.0);
    assert!((low - 6.0).abs() < 0.7, "low shelf {low} dB");
    assert!(mid.abs() < 0.7, "mid {mid} dB");
    assert!((high + 6.0).abs() < 0.7, "high shelf {high} dB");
}

#[test]
fn cuts_remove_the_extremes() {
    let mut rig = rig();
    rig.set(band(0, ON), 1.0);
    rig.set(band(0, FREQ), 500.0);
    rig.set(band(6, ON), 1.0);
    rig.set(band(6, FREQ), 4_000.0);
    assert!(measure(&mut rig, 50.0) < -20.0);
    assert!(measure(&mut rig, 16_000.0) < -20.0);
    assert!(measure(&mut rig, 1_500.0).abs() < 1.5);
}

#[test]
fn a_disabled_band_does_nothing() {
    let mut rig = rig();
    rig.set(band(3, GAIN), 12.0);
    rig.set(band(3, ON), 0.0);
    assert!(measure(&mut rig, 1_500.0).abs() < 0.05);
}

#[test]
fn a_sweep_and_an_impulse_stay_finite_at_extremes() {
    let mut rig = rig();
    for index in 0..7 {
        rig.set(band(index, FREQ), 20_000.0);
        rig.set(band(index, Q), 10.0);
        rig.set(band(index, ON), 1.0);
        if BANDS[index as usize].kind.has_gain() {
            rig.set(band(index, GAIN), 18.0);
        }
    }
    assert_finite(&rig.mono(&sweep(20.0, 20_000.0, 0.5, FRAMES)));
    assert_finite(&rig.mono(&impulse(0, 4_096)));
}

fn kind(kind: BandKind) -> f64 {
    kind.index() as f64
}

#[test]
fn a_band_switched_to_band_pass_keeps_only_its_centre() {
    let mut rig = rig();
    rig.set(band(3, TYPE), kind(BandKind::BandPass));
    rig.set(band(3, FREQ), 1_000.0);
    rig.set(band(3, Q), 2.0);
    assert!(measure(&mut rig, 1_000.0).abs() < 0.5);
    assert!(measure(&mut rig, 100.0) < -20.0);
    assert!(measure(&mut rig, 10_000.0) < -20.0);
}

#[test]
fn a_band_switched_to_notch_removes_its_centre() {
    let mut rig = rig();
    rig.set(band(2, TYPE), kind(BandKind::Notch));
    rig.set(band(2, FREQ), 1_000.0);
    assert!(measure(&mut rig, 1_000.0) < -30.0);
    assert!(measure(&mut rig, 100.0).abs() < 0.5);
}

#[test]
fn a_steeper_slope_cuts_harder() {
    let cut_at = |slope: f64| {
        let mut rig = rig();
        rig.set(band(0, ON), 1.0);
        rig.set(band(0, FREQ), 1_000.0);
        rig.set(band(0, SLOPE), slope);
        (measure(&mut rig, 250.0), measure(&mut rig, 1_000.0))
    };
    let (gentle, gentle_corner) = cut_at(0.0);
    let (steep, steep_corner) = cut_at(3.0);
    // Two octaves below: about -24 dB at 12 dB/oct, -96 dB at 48 dB/oct.
    assert!((gentle + 24.0).abs() < 3.0, "{gentle}");
    assert!(steep < -80.0, "{steep}");
    // Both stay Butterworth: -3 dB at the corner.
    assert!((gentle_corner + 3.0).abs() < 0.5, "{gentle_corner}");
    assert!((steep_corner + 3.0).abs() < 0.5, "{steep_corner}");
}

#[test]
fn a_cut_band_turned_into_a_shelf_uses_its_new_gain() {
    let mut rig = rig();
    rig.set(band(6, ON), 1.0);
    rig.set(band(6, TYPE), kind(BandKind::HighShelf));
    rig.set(band(6, FREQ), 2_000.0);
    rig.set(band(6, GAIN), 6.0);
    assert!((measure(&mut rig, 16_000.0) - 6.0).abs() < 0.7);
    assert!(measure(&mut rig, 100.0).abs() < 0.5);
}

#[test]
fn the_response_curve_follows_the_bands() {
    use crate::param::ParamId;
    let factory = factory();
    let instance = crate::registry::ProcessorFactory::create(&factory, &Default::default())
        .expect("eq builds");
    let params = instance.controller.params().to_vec();
    let mut values: std::collections::HashMap<ParamId, f64> = params
        .iter()
        .map(|param| (param.id, param.default))
        .collect();
    let flat = super::response::response_curve(&|id| values[&id]);
    assert!(flat.iter().all(|[_, y]| (y - 0.5).abs() < 1.0e-3));
    values.insert(ParamId(band(3, GAIN)), 12.0);
    let boosted = super::response::response_curve(&|id| values[&id]);
    let top = boosted.iter().map(|[_, y]| *y).fold(0.0, f32::max);
    // +12 dB on a -18..18 scale.
    assert!((top - 30.0 / 36.0).abs() < 0.02, "{top}");
}

#[test]
fn the_controller_reports_the_output_spectrum() {
    let factory = factory();
    let mut instance = crate::registry::ProcessorFactory::create(&factory, &Default::default())
        .expect("eq builds");
    assert_eq!(instance.controller.spectrum(), Some(Vec::new()));
    instance.processor.prepare(&crate::processor::ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let input = sine(2_000.0, 0.5, 8_192);
    let mut out_left = vec![0.0; BLOCK];
    let mut out_right = vec![0.0; BLOCK];
    for block in input.chunks(BLOCK) {
        let mut process = crate::processor::ProcessBlock {
            frames: block.len(),
            inputs: [block, block],
            outputs: [&mut out_left[..block.len()], &mut out_right[..block.len()]],
            sidechain: None,
            events: &[],
            transport: Default::default(),
        };
        assert_no_alloc::assert_no_alloc(|| instance.processor.process(&mut process));
    }
    let points = instance.controller.spectrum().unwrap_or_default();
    let peak = points
        .iter()
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .copied()
        .unwrap_or_default();
    let peak_hz = 20.0 * 1_000.0_f32.powf(peak[0]);
    assert!((peak_hz / 2_000.0).log2().abs() < 0.15, "{peak_hz}");
}
