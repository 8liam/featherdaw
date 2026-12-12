use crate::builtin::test_support::*;
use crate::registry::ProcessorFactory;
use crate::state::ProcessorState;

#[test]
fn both_pass_audio_through_bit_for_bit_and_fill_the_tap() {
    for factory in [
        super::visualizer::visualizer_factory(),
        super::visualizer::spectrum_factory(),
    ] {
        let tap = factory
            .create(&ProcessorState::default())
            .unwrap()
            .controller
            .visual_tap();
        assert!(tap.is_some(), "{}", factory.info().name);
        let mut rig = Rig::new(&factory);
        let left = noise(0.8, 4 * BLOCK, 7);
        let right = sine(440.0, 0.5, 4 * BLOCK);
        let [out_left, out_right] = rig.run(&left, &right);
        assert_eq!(out_left, left);
        assert_eq!(out_right, right);
    }
}

#[test]
fn the_tap_sees_the_audio_and_meters_follow() {
    let factory = super::visualizer::visualizer_factory();
    let instance = factory.create(&ProcessorState::default()).unwrap();
    let tap = instance.controller.visual_tap().unwrap();
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    let loud = vec![0.5_f32; 48_000];
    rig.run(&loud, &loud);
    assert_eq!(tap.sample_rate(), SAMPLE_RATE);
    let levels = tap.levels();
    assert!((levels.peak[0] - 0.5).abs() < 1e-6, "{levels:?}");
    assert!((levels.rms[1] - 0.5).abs() < 0.01, "{levels:?}");
    let (mut l, mut r) = (Vec::new(), Vec::new());
    tap.snapshot(16, &mut l, &mut r);
    assert_eq!(l, vec![0.5; 16]);
    // Silence: the peak falls with the release, the RMS decays.
    rig.run(&vec![0.0; 144_000], &vec![0.0; 144_000]);
    let quiet = tap.levels();
    assert!(quiet.peak[0] < 0.01, "{quiet:?}");
    assert!(quiet.rms[0] < 0.01, "{quiet:?}");
}
