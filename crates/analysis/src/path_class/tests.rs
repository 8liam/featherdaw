use std::path::Path;

use super::{class_from_name, class_from_path};
use crate::types::SampleClass;

fn class(path: &str) -> Option<SampleClass> {
    class_from_path(Path::new(path))
}

#[test]
fn folder_names_from_real_kits() {
    assert_eq!(class("/lib/Kit/snares/SN 04.wav"), Some(SampleClass::Snare));
    assert_eq!(
        class("/lib/Kit/Cclaps/Cclap 2.wav"),
        Some(SampleClass::Clap)
    );
    assert_eq!(class("/lib/Kit/hats/purk.wav"), Some(SampleClass::Hat));
    assert_eq!(class("/lib/Kit/chants/hey.wav"), Some(SampleClass::Chant));
    assert_eq!(class("/lib/Kit/Kicks/thump.wav"), Some(SampleClass::Kick));
    assert_eq!(class("/lib/Kit/808s/Boom.wav"), Some(SampleClass::Bass808));
    assert_eq!(class("/lib/Kit/Vox/tag.wav"), Some(SampleClass::Vocal));
}

#[test]
fn the_stem_beats_its_folder() {
    assert_eq!(class("/lib/Kit/Bass/rain.wav"), Some(SampleClass::Fx));
    assert_eq!(class("/lib/Kit/Bass/woosh.wav"), Some(SampleClass::Fx));
    assert_eq!(class("/lib/Kit/Kicks/scratch 3.wav"), Some(SampleClass::Fx));
    assert_eq!(class("/lib/Kit/Kicks/riser.wav"), Some(SampleClass::Riser));
    assert_eq!(class("/lib/Kit/Bass/lead_C.wav"), Some(SampleClass::Tonal));
}

#[test]
fn specific_words_win_inside_one_name() {
    assert_eq!(class_from_name("808 Kick"), Some(SampleClass::Kick));
    assert_eq!(class_from_name("Open Hat 2"), Some(SampleClass::OpenHat));
    assert_eq!(class_from_name("OpenHat_01"), Some(SampleClass::OpenHat));
    assert_eq!(class_from_name("Snare Rim"), Some(SampleClass::Rim));
    assert_eq!(class_from_name("hi hat"), Some(SampleClass::Hat));
    assert_eq!(class_from_name("Drum Loop 120"), Some(SampleClass::Loop));
    assert_eq!(class_from_name("808_C#"), Some(SampleClass::Bass808));
    assert_eq!(class_from_name("FX riser"), Some(SampleClass::Riser));
}

#[test]
fn plurals_and_glued_words_match() {
    assert_eq!(class_from_name("claps"), Some(SampleClass::Clap));
    assert_eq!(class_from_name("snares"), Some(SampleClass::Snare));
    assert_eq!(class_from_name("rides"), Some(SampleClass::Cymbal));
    assert_eq!(class_from_name("kick01"), Some(SampleClass::Kick));
    assert_eq!(class_from_name("subbass"), Some(SampleClass::Bass));
}

#[test]
fn short_words_do_not_match_inside_others() {
    assert_eq!(class_from_name("chat"), None);
    assert_eq!(class_from_name("prime"), None);
    assert_eq!(class_from_name("vintage"), None);
    assert_eq!(class_from_name("whatever"), None);
    assert_eq!(class_from_name("Samples"), None);
    assert_eq!(class_from_name("Drum Kit Vol 2"), None);
}

#[test]
fn only_nearby_folders_count() {
    assert_eq!(class("/Bass Pack/a/b/c/one.wav"), None);
    assert_eq!(class("/Bass Pack/a/b/one.wav"), Some(SampleClass::Bass));
}
