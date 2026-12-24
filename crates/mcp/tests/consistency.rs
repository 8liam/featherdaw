#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Headless runs of the checks in `common::checks`; `live.rs` runs the same
//! checks against the fake app.

mod common;

use common::{Client, Sandbox, checks};

fn headless() -> (Sandbox, Client) {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let client = Client::spawn(&sandbox);
    (sandbox, client)
}

#[test]
fn sampler_channels_take_sampler_params_headless() {
    let (sandbox, mut client) = headless();
    checks::sampler_channel_params(&mut client, &sandbox);
}

#[test]
fn choice_params_take_labels_headless() {
    let (_sandbox, mut client) = headless();
    checks::choice_params_take_labels(&mut client);
}

#[test]
fn preset_shapes_match_headless() {
    let (_sandbox, mut client) = headless();
    checks::preset_shapes_match(&mut client);
}

#[test]
fn unsaved_changes_need_discard_headless() {
    let (_sandbox, mut client) = headless();
    checks::unsaved_changes_need_discard(&mut client);
}

#[test]
fn empty_template_is_empty_headless() {
    let (_sandbox, mut client) = headless();
    checks::empty_template_is_empty(&mut client);
}

#[test]
fn flp_import_opens_untitled_headless() {
    let (sandbox, mut client) = headless();
    checks::flp_import_opens_untitled(&mut client, &sandbox);
}

#[test]
fn flp_import_stands_in_for_factory_samples_headless() {
    let (sandbox, mut client) = headless();
    checks::flp_import_stands_in_for_factory_samples(&mut client, &sandbox);
}

#[test]
fn edits_land_in_renders_headless() {
    let (sandbox, mut client) = headless();
    checks::edits_land_in_renders(&mut client, &sandbox);
}

#[test]
fn params_carry_units_headless() {
    let (_sandbox, mut client) = headless();
    checks::params_carry_units(&mut client);
}

#[test]
fn style_effect_presets_load_headless() {
    let (_sandbox, mut client) = headless();
    checks::style_effect_presets_load(&mut client);
}

#[test]
fn prism_rage_presets_list_and_load_headless() {
    let (_sandbox, mut client) = headless();
    checks::prism_rage_presets_list_and_load(&mut client);
}

#[test]
fn genre_pack_presets_list_and_load_headless() {
    let (_sandbox, mut client) = headless();
    checks::genre_pack_presets_list_and_load(&mut client);
}

#[test]
fn genre_chains_place_new_effects_headless() {
    let (_sandbox, mut client) = headless();
    checks::genre_chains_place_new_effects(&mut client);
}

#[test]
fn vocoder_talks_through_a_sidechain_synth_headless() {
    let (sandbox, mut client) = headless();
    checks::vocoder_talks_through_a_sidechain_synth(&mut client, &sandbox);
}

#[test]
fn note_tools_edit_a_lane_headless() {
    let (_sandbox, mut client) = headless();
    common::checks::note_tools_edit_a_lane(&mut client);
}

#[test]
fn check_mix_finds_a_buried_lead_headless() {
    let (sandbox, mut client) = headless();
    checks::check_mix_finds_a_buried_lead(&mut client, &sandbox);
}

#[test]
fn check_notes_finds_a_clash_headless() {
    let (sandbox, mut client) = headless();
    checks::check_notes_finds_a_clash(&mut client, &sandbox);
}

#[test]
fn audition_measures_sounds_headless() {
    let (sandbox, mut client) = headless();
    checks::audition_measures_sounds(&mut client, &sandbox);
}

#[test]
fn view_audio_returns_a_picture_headless() {
    let (sandbox, mut client) = headless();
    checks::view_audio_returns_a_picture(&mut client, &sandbox);
}

#[test]
fn params_set_by_name_headless() {
    let (_sandbox, mut client) = headless();
    checks::params_set_by_name(&mut client);
}
