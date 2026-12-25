//! Class and root pitch on synthesized drum hits, 808s and effects.

mod common;

use common::{
    RATE, clap, closed_hat, eight_o_eight, kick, low_noise, phrase, riser, snare, swelled_tone,
    tone, write_wav,
};
use studio_analysis::{ClassSource, SampleClass, analyze_file, analyze_samples};

fn class_of(samples: &[f32]) -> Option<SampleClass> {
    let analysis = analyze_samples(samples, RATE).ok()?;
    println!(
        "{:?} onsets {} root {:?} {:?}",
        analysis.class, analysis.onset_count, analysis.root_pitch, analysis.features
    );
    Some(analysis.class)
}

#[test]
fn rolled_off_hat_is_a_hat() {
    assert_eq!(class_of(&closed_hat()), Some(SampleClass::Hat));
}

#[test]
fn snare_with_body_is_a_snare() {
    assert_eq!(class_of(&snare()), Some(SampleClass::Snare));
}

#[test]
fn clap_without_body_is_a_clap() {
    assert_eq!(class_of(&clap(2_500.0)), Some(SampleClass::Clap));
}

#[test]
fn bright_clap_is_still_a_clap_not_a_hat() {
    assert_eq!(class_of(&clap(4_000.0)), Some(SampleClass::Clap));
}

#[test]
fn low_noise_is_fx_not_bass() {
    assert_eq!(class_of(&low_noise(400.0, 2.0)), Some(SampleClass::Fx));
}

#[test]
fn sustained_low_tone_with_a_soft_attack_is_bass() {
    assert_eq!(
        class_of(&swelled_tone(65.0, 2.0, 0.15)),
        Some(SampleClass::Bass)
    );
}

#[test]
fn short_melodic_phrase_stays_tonal() {
    assert_eq!(
        class_of(&phrase(&[440.0, 523.25, 659.26], 0.3)),
        Some(SampleClass::Tonal)
    );
}

#[test]
fn short_low_sine_is_a_kick() {
    assert_eq!(class_of(&kick(0.5)), Some(SampleClass::Kick));
}

#[test]
fn long_low_glide_is_an_808() {
    assert_eq!(
        class_of(&eight_o_eight(110.0, 55.0, 2.0)),
        Some(SampleClass::Bass808)
    );
}

#[test]
fn swelling_noise_is_a_riser_not_a_kick() {
    assert_eq!(class_of(&riser(2.0)), Some(SampleClass::Riser));
}

#[test]
fn sustained_mid_tone_is_tonal() {
    assert_eq!(class_of(&tone(440.0, 1.5)), Some(SampleClass::Tonal));
}

#[test]
fn eight_o_eight_root_ignores_the_glide() {
    let analysis = analyze_samples(&eight_o_eight(110.0, 55.0, 2.0), RATE).unwrap();
    let root = analysis.root_pitch.expect("an 808 has a root pitch");
    println!("808 root {root:?}");
    assert_eq!(root.midi, 33);
    assert_eq!(root.name, "A1");
    assert!(root.cents.abs() < 5.0, "cents {}", root.cents);
    assert!((root.hz - 55.0).abs() < 0.3, "hz {}", root.hz);
    assert!(root.confidence >= 0.5, "confidence {}", root.confidence);
}

#[test]
fn detuned_root_reports_cents() {
    // C2 (65.41 Hz) raised by 20 cents.
    let hz = 65.406 * 2.0_f32.powf(20.0 / 1200.0);
    let root = analyze_samples(&eight_o_eight(hz * 1.5, hz, 1.5), RATE)
        .unwrap()
        .root_pitch
        .unwrap();
    println!("detuned root {root:?}");
    assert_eq!(root.midi, 36);
    assert!((root.cents - 20.0).abs() < 5.0, "cents {}", root.cents);
}

#[test]
fn mid_one_shot_root_and_middle_c_naming() {
    let root = analyze_samples(&tone(261.63, 1.0), RATE)
        .unwrap()
        .root_pitch
        .unwrap();
    assert_eq!(root.midi, 60);
    assert_eq!(root.name, "C4");
}

#[test]
fn noisy_hits_have_no_root_pitch() {
    for samples in [closed_hat(), snare(), clap(2_500.0), clap(4_000.0)] {
        let analysis = analyze_samples(&samples, RATE).unwrap();
        assert!(analysis.root_pitch.is_none(), "{:?}", analysis.root_pitch);
    }
}

#[test]
fn folder_words_override_the_audio_guess() {
    let dir = tempfile::tempdir().unwrap();
    let snares = dir.path().join("snares");
    std::fs::create_dir(&snares).unwrap();
    // A kick-like sound filed under snares/ with an uninformative name.
    let path = snares.join("SN 04.wav");
    write_wav(&path, &kick(0.5)).unwrap();
    let analysis = analyze_file(&path).unwrap();
    assert_eq!(analysis.class, SampleClass::Snare);
    assert_eq!(analysis.audio_class, SampleClass::Kick);
    assert_eq!(analysis.class_source, ClassSource::Path);

    // Deep enough that the temporary folder's random name is not read as a
    // class word: ".tmp5fx3ab" would make this an effect.
    let misc = dir.path().join("Misc").join("Misc").join("Misc");
    std::fs::create_dir_all(&misc).unwrap();
    let plain = misc.join("untitled.wav");
    write_wav(&plain, &kick(0.5)).unwrap();
    let analysis = analyze_file(&plain).unwrap();
    assert_eq!(analysis.class, SampleClass::Kick);
    assert_eq!(analysis.class_source, ClassSource::Audio);
}

#[test]
fn a_far_loops_folder_does_not_make_a_one_shot_a_loop() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir
        .path()
        .join("Loops & One Shots")
        .join("Melodic")
        .join("Misc");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("untitled.wav");
    write_wav(&path, &kick(0.5)).unwrap();
    let analysis = analyze_file(&path).unwrap();
    assert_eq!(analysis.class, SampleClass::Kick);
    assert_eq!(analysis.class_source, ClassSource::Audio);
}
