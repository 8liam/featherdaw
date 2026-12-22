use std::collections::HashSet;
use std::path::Path;

use super::*;
use crate::builtin::*;
use crate::{
    Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorConfig, ProcessorId,
    ProcessorKind, Registry,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};
const SECONDS: usize = 1;
const AUDIBLE: f32 = 0.01;
const INSTRUMENT_IDS: [&str; 6] = [SYNTH_ID, TRIOSC_ID, KICK_ID, DRUMS_ID, SAMPLER_ID, FM_ID];
const EFFECT_IDS: [&str; 23] = [
    DESCANT_ID,
    REVERB_ID,
    DELAY_ID,
    COMPRESSOR_ID,
    EQ_ID,
    DISTORTION_ID,
    FLOORLINE_ID,
    UNDERTOW_ID,
    GRAINHAZE_ID,
    SHIFT_ID,
    TRISQUASH_ID,
    TAPE_ID,
    DUCKER_ID,
    GRIT_ID,
    DEESSER_ID,
    DOUBLER_ID,
    RIDER_ID,
    FORMANT_ID,
    PLATE_ID,
    SPRING_ID,
    SHIMMER_ID,
    ROTARY_ID,
    TREMOLO_ID,
];

fn all() -> Vec<(FactoryPreset, Preset)> {
    factory_presets(&Registry::with_builtins()).expect("factory presets build")
}

/// Peak of the left channel after `seconds`, with a note held or noise fed in.
fn render(config: &ProcessorConfig, instrument: bool) -> f32 {
    render_key(config, instrument, 48)
}

/// `render` with the held note on `key`.
fn render_key(config: &ProcessorConfig, instrument: bool, key: u8) -> f32 {
    let mut instance = Registry::with_builtins()
        .instantiate(config, &SETUP)
        .expect("instantiates");
    let frames = RATE as usize * SECONDS;
    let mut peak = 0.0_f32;
    let mut seed = 1_u32;
    for start in (0..frames).step_by(BLOCK) {
        let input: Vec<f32> = (0..BLOCK)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                if instrument {
                    0.0
                } else {
                    0.3 * (seed as f32 / u32::MAX as f32 * 2.0 - 1.0)
                }
            })
            .collect();
        let note = NoteEvent {
            key,
            velocity: 1.0,
            channel: 0,
            note_id: None,
            glide: Default::default(),
            fine_pitch: 0.0,
        };
        let events = [Event {
            offset: 0,
            kind: EventKind::NoteOn(note),
        }];
        let (mut left, mut right) = (vec![f32::NAN; BLOCK], vec![f32::NAN; BLOCK]);
        let mut block = ProcessBlock {
            frames: BLOCK,
            inputs: [&input, &input],
            outputs: [&mut left, &mut right],
            sidechain: None,
            events: if instrument && start == 0 {
                &events
            } else {
                &[]
            },
            transport: Default::default(),
        };
        instance.processor.process(&mut block);
        for sample in left.iter().chain(&right) {
            assert!(sample.is_finite(), "non-finite output");
            peak = peak.max(sample.abs());
        }
    }
    peak
}

#[test]
fn a_preset_survives_text_and_back() {
    for (_, preset) in all() {
        let text = preset.to_json().expect("serializes");
        assert_eq!(Preset::from_json(&text).expect("parses"), preset);
    }
}

#[test]
fn sampler_blob_and_unsorted_params_survive_the_round_trip() {
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = crate::StateBlob(b"pack:/Drums/Kicks/Kick - Deep.wav".to_vec());
    config.state.params = vec![
        crate::ParamValue {
            id: crate::ParamId(3),
            value: 0.5,
        },
        crate::ParamValue {
            id: crate::ParamId(1),
            value: 20.0,
        },
    ];
    let preset = Preset::new("Mine", config);
    assert_eq!(preset.config.state.params[0].id, crate::ParamId(1));
    let back = Preset::from_json(&preset.to_json().expect("serializes")).expect("parses");
    assert_eq!(back, preset);
    assert_eq!(back.name, "Mine");
}

#[test]
fn newer_and_malformed_files_are_refused() {
    let preset = all().remove(0).1;
    let text = preset
        .to_json()
        .expect("serializes")
        .replace("\"version\": 1", "\"version\": 99");
    assert!(matches!(
        Preset::from_json(&text),
        Err(PresetError::NewerFormat { found: 99, .. })
    ));
    assert!(matches!(
        Preset::from_json("{\"name\": 1}"),
        Err(PresetError::Json(_))
    ));
}

#[test]
fn every_built_in_has_the_promised_number_of_presets() {
    let presets = all();
    for id in INSTRUMENT_IDS {
        let count = presets
            .iter()
            .filter(|(entry, _)| entry.processor == id)
            .count();
        assert!(count >= 4, "{id} has {count} presets");
    }
    for id in EFFECT_IDS {
        let count = presets
            .iter()
            .filter(|(entry, _)| entry.processor == id && entry.folder != super::vocal_pack::CHAIN)
            .count();
        assert!((2..=4).contains(&count), "{id} has {count} presets");
    }
    let stack = presets
        .iter()
        .filter(|(entry, _)| entry.processor == STACK_ID)
        .count();
    assert!(stack >= 16, "{STACK_ID} has {stack} presets");
    for (id, least) in [
        (HEXFM_ID, 16),
        (STRAND_ID, 10),
        (GRAIN_ID, 6),
        (DUSTDECK_ID, 6),
        (TIDELINE_ID, 6),
        (VOCODER_ID, 6),
        (STEPBASS_ID, 8),
        (THUMP_ID, 4),
        (TINES_ID, 8),
        (DRAWBAR_ID, 10),
        (BELLWOOD_ID, 10),
        (XENOLOGY_ID, 24),
        (WAVETABLE_ID, 18),
        (FILAMENT_ID, 10),
        (ATLAS_ID, 16),
        (STUTTER_ID, 8),
        (SLACKLINE_ID, 8),
    ] {
        let count = presets
            .iter()
            .filter(|(entry, _)| entry.processor == id)
            .count();
        assert!(count >= least, "{id} has {count} presets");
    }
    let mut names = HashSet::new();
    for (entry, _) in &presets {
        assert!(
            names.insert(entry.relative_path()),
            "duplicate {}",
            entry.name
        );
    }
}

#[test]
fn a_misspelled_parameter_is_an_error() {
    let entry = FactoryPreset {
        processor: SYNTH_ID,
        folder: "Instruments/Synth",
        name: "Bad",
        values: &[("Cuttoff", 1000.0)],
        sample: None,
    };
    assert!(matches!(
        entry.build(&Registry::with_builtins()),
        Err(PresetError::UnknownParam { .. })
    ));
    let entry = FactoryPreset {
        values: &[("Cutoff", 1.0e9)],
        ..entry
    };
    assert!(matches!(
        entry.build(&Registry::with_builtins()),
        Err(PresetError::OutOfRange { .. })
    ));
}

#[test]
fn factory_instrument_presets_make_sound() {
    let registry = Registry::with_builtins();
    for (entry, preset) in all() {
        let kind = registry
            .get(&preset.config.processor)
            .expect("registered")
            .info()
            .kind;
        if kind == ProcessorKind::Instrument {
            let peak = render(&preset.config, true);
            assert!(peak > AUDIBLE, "{} is silent: {peak}", entry.name);
        }
    }
}

#[test]
fn factory_effect_presets_pass_audio() {
    let registry = Registry::with_builtins();
    for (entry, preset) in all() {
        let kind = registry
            .get(&preset.config.processor)
            .expect("registered")
            .info()
            .kind;
        if kind == ProcessorKind::Effect {
            let peak = render(&preset.config, false);
            assert!(peak > AUDIBLE, "{} is silent: {peak}", entry.name);
        }
    }
}

#[test]
fn the_files_in_assets_match_the_generator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets");
    for (entry, preset) in all() {
        let path = root.join(entry.relative_path());
        let text = std::fs::read_to_string(&path).expect("preset file exists; run gen_presets");
        assert_eq!(
            text,
            preset.to_json().expect("serializes"),
            "{} is stale; run gen_presets",
            path.display()
        );
    }
}

/// Peak a bank preset may reach on one full-velocity note: -3 dBFS, so a
/// handful stacked in a song leave the master room before its limiter.
const BANK_PEAK: f32 = 0.7;

#[test]
fn bank_presets_are_gain_staged_on_their_role_key() {
    let bank: Vec<String> = super::bank::BANK.iter().map(FactoryPreset::id).collect();
    for (entry, preset) in all() {
        if !bank.contains(&entry.id()) {
            continue;
        }
        let key = tags_of(&entry.id()).and_then(|tags| tags.key).unwrap_or(48);
        let peak = render_key(&preset.config, true, key);
        assert!(
            (AUDIBLE..BANK_PEAK).contains(&peak),
            "{} peaks at {peak} on key {key}",
            entry.id()
        );
    }
}

/// Quietest peak a genre bank preset may have on one full-velocity note:
/// -30 dBFS, so every one is clearly audible on its own.
const GENRE_FLOOR: f32 = 0.0316;

#[test]
fn genre_bank_presets_peak_between_minus_30_and_minus_3_dbfs() {
    let genre: Vec<String> = super::underground::UNDERGROUND
        .iter()
        .chain(super::prism_rage::PRISM_RAGE)
        .chain(
            super::atlas::ATLAS_PRESETS
                .iter()
                .map(|atlas| &atlas.preset),
        )
        .map(FactoryPreset::id)
        .collect();
    let mut checked = 0;
    for (entry, preset) in all() {
        if !genre.contains(&entry.id()) {
            continue;
        }
        let key = tags_of(&entry.id()).and_then(|tags| tags.key).unwrap_or(48);
        let peak = render_key(&preset.config, true, key);
        assert!(
            (GENRE_FLOOR..BANK_PEAK).contains(&peak),
            "{} peaks at {peak} on key {key}",
            entry.id()
        );
        checked += 1;
    }
    assert_eq!(checked, genre.len());
}

#[test]
fn atlas_presets_save_their_layer_patches() {
    let entry = find_factory_preset("Instruments/Atlas/Cathedral Ahh").expect("in the bank");
    let preset = build_factory_preset(entry).expect("builds");
    let state = AtlasState::from_blob(&preset.config.state.blob).expect("layer JSON");
    assert_eq!(
        state.layers[0],
        Some(AtlasPatch::Builtin {
            name: "Air Choir".to_owned()
        })
    );
    assert!(state.layers[2].is_none());
    let typo = FactoryPreset {
        name: "Not In The Table",
        ..*entry
    };
    // A name missing from the Atlas table falls back to the default patch.
    assert!(typo.build(&Registry::with_builtins()).is_ok());
}

#[test]
fn a_factory_preset_is_found_and_built_by_its_id() {
    let entry = find_factory_preset("Instruments/Synth/Clean Sine Sub").expect("in the bank");
    let preset = build_factory_preset(entry).expect("builds");
    assert_eq!(preset.config.processor.as_str(), SYNTH_ID);
    assert!(find_factory_preset("Instruments/Synth/Nope").is_none());
}
