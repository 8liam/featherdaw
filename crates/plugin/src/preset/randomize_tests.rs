use crate::builtin::{DELAY_ID, SOFT_CLIPPER_ID, SYNTH_ID};
use crate::{
    Preset, ProcessorConfig, ProcessorId, RandomAmount, builtin_params, clean_tags, factory_tags,
    is_level_param, randomize_state,
};

fn config(id: &str) -> ProcessorConfig {
    ProcessorConfig::new(ProcessorId::new(id))
}

fn in_range(config: &ProcessorConfig, randomized: &crate::ProcessorState) {
    for param in builtin_params(config).unwrap() {
        if let Some(value) = randomized.param(param.id) {
            assert!(
                (param.min..=param.max).contains(&value),
                "{} = {value} outside {}..{}",
                param.name,
                param.min,
                param.max
            );
        }
    }
}

#[test]
fn every_amount_keeps_values_in_range_and_skips_levels() {
    for id in [SYNTH_ID, DELAY_ID, SOFT_CLIPPER_ID] {
        let config = config(id);
        let params = builtin_params(&config).unwrap();
        for amount in [RandomAmount::Subtle, RandomAmount::Wild] {
            for seed in 0..20 {
                let state = randomize_state(&config.state, &params, amount, seed);
                in_range(&config, &state);
                for param in params.iter().filter(|param| is_level_param(param)) {
                    assert_eq!(state.param(param.id), None, "{id} {} moved", param.name);
                }
            }
        }
    }
}

#[test]
fn the_soft_clipper_output_is_a_level_param() {
    let params = builtin_params(&config(SOFT_CLIPPER_ID)).unwrap();
    assert!(
        params
            .iter()
            .any(|param| param.name == "Output" && is_level_param(param))
    );
}

#[test]
fn subtle_stays_near_and_wild_moves_far() {
    let config = config(SYNTH_ID);
    let params = builtin_params(&config).unwrap();
    let distance = |amount| {
        let state = randomize_state(&config.state, &params, amount, 7);
        params
            .iter()
            .map(|param| {
                let value = state.param(param.id).unwrap_or(param.default);
                (param.to_normalized(value) - param.to_normalized(param.default)).abs()
            })
            .fold(0.0_f64, f64::max)
    };
    assert!(distance(RandomAmount::Subtle) <= 0.1 + 1e-9);
    assert!(distance(RandomAmount::Wild) > 0.1);
}

#[test]
fn a_seed_always_gives_the_same_result() {
    let config = config(DELAY_ID);
    let params = builtin_params(&config).unwrap();
    let first = randomize_state(&config.state, &params, RandomAmount::Wild, 42);
    assert_eq!(
        first,
        randomize_state(&config.state, &params, RandomAmount::Wild, 42)
    );
    assert_ne!(
        first,
        randomize_state(&config.state, &params, RandomAmount::Wild, 43)
    );
}

#[test]
fn hosted_processors_have_no_builtin_params() {
    assert!(builtin_params(&config("au:aufx:dely:appl")).is_none());
}

#[test]
fn tags_are_cleaned_and_old_files_read_without_them() {
    assert_eq!(
        clean_tags([" Dark ", "dark", "", "Warm Pad"]),
        vec!["dark".to_owned(), "warm pad".to_owned()]
    );
    let preset = Preset::new("Mine", config(SYNTH_ID)).with_tags(["Lead"]);
    let text = preset.to_json().unwrap();
    assert_eq!(Preset::from_json(&text).unwrap(), preset);
    let untagged = Preset::new("Old", config(SYNTH_ID)).to_json().unwrap();
    assert!(!untagged.contains("tags"));
    assert!(Preset::from_json(&untagged).unwrap().tags.is_empty());
}

#[test]
fn factory_tags_start_with_the_role() {
    let tagged = crate::factory_entries()
        .map(|entry| entry.id())
        .find(|id| crate::tags_of(id).is_some())
        .unwrap();
    let tags = factory_tags(&tagged);
    assert_eq!(tags[0], crate::tags_of(&tagged).unwrap().role.as_str());
}
