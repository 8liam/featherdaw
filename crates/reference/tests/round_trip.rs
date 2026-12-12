#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Round trip: a known song built from plain commands is rendered,
//! analyzed as a reference, rebuilt in a fresh project from its profile,
//! rendered again and compared.

mod fixture;

use std::path::Path;
use std::sync::Arc;

use studio_compose::{Key, ScaleKind};
use studio_core::Project;
use studio_plugin::Registry;
use studio_reference::{
    CompareResponse, Meter, Overrides, PlanOptions, Similarity, Source, Targets, analyze_reference,
    compare_to_reference, key_name, plan_from_reference, render, targets,
};

const COMPARE_RATE: u32 = 44_100;
/// A rebuild keeps tempo, key, loop, groove and structure but uses other
/// presets, voicings, a new melody and its own master chain (it scored 91
/// when written). 70 sits above a song that shares the groove and
/// structure but has another tempo, key and loop (it scored 41; asserted at
/// or under 60) and under the reference against itself (100; asserted at or
/// over 95).
const REBUILD_MIN_SCORE: f32 = 70.0;
const SELF_MIN_SCORE: f32 = 95.0;
const OTHER_MAX_SCORE: f32 = 60.0;

fn report(label: &str, compared: &CompareResponse) {
    println!("{label}: {}", compared.summary);
    for dimension in &compared.dimensions {
        println!(
            "  {:<13} {:>4.0}%  ref {}  got {}",
            dimension.name,
            dimension.score * 100.0,
            dimension.reference,
            dimension.rendered
        );
    }
    println!(
        "  rendered key {} ({:.2}), warnings {:?}",
        key_name(compared.rendered.key.value),
        compared.rendered.key.confidence,
        compared.rendered.warnings
    );
    for suggestion in &compared.suggestions {
        println!(
            "  -> {} {} ({})",
            suggestion.tool, suggestion.arguments, suggestion.reason
        );
    }
}

fn rebuild(reference: &Path, overrides: &Overrides, out: &Path) -> (Project, String) {
    let registry = Arc::new(Registry::with_builtins());
    let (_, profile) = analyze_reference(reference, overrides).unwrap();
    let fresh = Project::new_default();
    let planned = plan_from_reference(
        &fresh,
        Arc::clone(&registry),
        &profile,
        &PlanOptions::default(),
    )
    .unwrap();
    let plan_json = serde_json::to_string(&planned.plan).unwrap();
    // The plan, applied for real, leads to the project it predicted.
    let mut applied = fresh.clone();
    studio_mixassist::apply_plan(&mut applied, &planned.plan).unwrap();
    assert_eq!(applied, planned.project);
    println!("{}", planned.notes.join("\n"));
    render(&planned.project, &registry, out, COMPARE_RATE).unwrap();
    (planned.project, plan_json)
}

#[test]
fn rebuilds_a_known_song_and_scores_it() {
    let dir = tempfile::tempdir().unwrap();
    let reference = dir.path().join("reference.wav");
    fixture::render(&fixture::reference_project(), &reference);

    let (analysis, profile) = analyze_reference(&reference, &Overrides::default()).unwrap();
    println!("{}", studio_reference::summary(&profile));
    assert!(
        (profile.tempo.value - fixture::BPM as f32).abs() <= 1.0,
        "tempo {}",
        profile.tempo.value
    );
    assert_eq!(key_name(profile.key.value), "A minor");
    assert_eq!(profile.progression.value.numerals, "i-VI-III-VII");
    assert_eq!(profile.progression.value.beats_per_chord, 4);
    let kick = &profile.drums.value.kick;
    for (step, value) in kick.iter().enumerate() {
        assert_eq!(*value > 0.5, step % 4 == 0, "kick {kick:?}");
    }
    assert!(profile.drums.value.four_on_the_floor);
    assert!(
        profile
            .arrangement
            .value
            .iter()
            .any(|section| section.start_bar.abs_diff(fixture::INTRO_BARS as u32) <= 1),
        "sections {:?}",
        profile.arrangement.value
    );
    assert!(analysis.duration_secs > 40.0);

    let itself = compare_to_reference(
        &reference,
        &Overrides::default(),
        &reference,
        &Targets::default(),
    )
    .unwrap();
    report("reference vs itself", &itself);
    assert!(itself.score >= SELF_MIN_SCORE, "{}", itself.summary);

    plans_other_options(&reference);
    mix_reuses_the_master_limiter(&reference);

    let rebuilt = dir.path().join("rebuilt.wav");
    let (project, plan_json) = rebuild(&reference, &Overrides::default(), &rebuilt);
    assert!(
        project
            .channels
            .iter()
            .any(|channel| channel.name == "Lead"),
        "a default rebuild carries a new melody"
    );
    assert!(
        !plan_json.contains(reference.to_string_lossy().as_ref()),
        "the reference never enters the project"
    );
    let found = targets(&project, &Registry::with_builtins()).unwrap();
    assert!(found.limiter_gain.is_some() && found.eq_gains.iter().all(Option::is_some));
    let compared =
        compare_to_reference(&reference, &Overrides::default(), &rebuilt, &found).unwrap();
    report("rebuild vs reference", &compared);
    let got = &compared.rendered;
    assert!(
        compared.diffs.tempo_bpm.abs() <= 1.0,
        "{}",
        compared.summary
    );
    assert_eq!(key_name(got.key.value), "A minor", "{}", compared.summary);
    assert_ne!(got.key.source, Source::Default, "{}", compared.summary);
    assert_eq!(
        got.progression.value.numerals, "i-VI-III-VII",
        "{}",
        compared.summary
    );
    assert!(compared.score >= REBUILD_MIN_SCORE, "{}", compared.summary);

    let other = dir.path().join("other.wav");
    let elsewhere = Overrides {
        bpm: Some(96.0),
        key: Some(Key::new("E".parse().unwrap(), ScaleKind::Major)),
        progression: Some("I-V-vi-IV".into()),
        ..Overrides::default()
    };
    rebuild(&reference, &elsewhere, &other);
    let contrast = compare_to_reference(
        &reference,
        &Overrides::default(),
        &other,
        &Targets::default(),
    )
    .unwrap();
    report("other song vs reference", &contrast);
    assert!(contrast.score <= OTHER_MAX_SCORE, "{}", contrast.summary);
}

/// Loose similarity, half time and a 3/4 meter each plan and apply cleanly
/// (no master chain, so no measuring render).
fn plans_other_options(reference: &Path) {
    let registry = Arc::new(Registry::with_builtins());
    let variants = [
        (
            Overrides::default(),
            PlanOptions {
                similarity: Similarity::Loose,
                ..PlanOptions::default()
            },
        ),
        (
            Overrides {
                half_time: Some(true),
                ..Overrides::default()
            },
            PlanOptions::default(),
        ),
        (
            Overrides {
                time_signature: Some(Meter {
                    numerator: 3,
                    denominator: 4,
                }),
                ..Overrides::default()
            },
            PlanOptions::default(),
        ),
    ];
    for (overrides, options) in variants {
        let (_, profile) = analyze_reference(reference, &overrides).unwrap();
        let options = PlanOptions {
            bars: Some(8),
            master: Some(false),
            ..options
        };
        let fresh = Project::new_default();
        let planned =
            plan_from_reference(&fresh, Arc::clone(&registry), &profile, &options).unwrap();
        let mut applied = fresh.clone();
        studio_mixassist::apply_plan(&mut applied, &planned.plan).unwrap();
        assert_eq!(applied, planned.project, "{overrides:?} {options:?}");
    }
}

/// The mix assistant's stages, appended as `build_from_reference` does with
/// `mix: true`, apply cleanly and reuse the rebuild's master limiter.
fn mix_reuses_the_master_limiter(reference: &Path) {
    let registry = Arc::new(Registry::with_builtins());
    let (_, profile) = analyze_reference(reference, &Overrides::default()).unwrap();
    let options = PlanOptions {
        bars: Some(4),
        ..PlanOptions::default()
    };
    let fresh = Project::new_default();
    let mut planned =
        plan_from_reference(&fresh, Arc::clone(&registry), &profile, &options).unwrap();
    let started = std::time::Instant::now();
    let mix = studio_mixassist::MixAnalyzeRequest {
        target_lufs: profile.mix.value.integrated_lufs,
        ..studio_mixassist::MixAnalyzeRequest::default()
    };
    let suggested =
        studio_mixassist::mix_analyze(&planned.project, Arc::clone(&registry), &mix).unwrap();
    println!("mix_analyze took {:?}", started.elapsed());
    planned.plan.stages.extend(suggested.plan.stages);
    let mut applied = fresh.clone();
    studio_mixassist::apply_plan(&mut applied, &planned.plan).unwrap();
    let master = &applied.mixer.tracks[0];
    let limiters = master
        .effects
        .iter()
        .filter(|effect| effect.processor.processor.as_str() == studio_plugin::builtin::LIMITER_ID)
        .count();
    assert_eq!(limiters, 1);
}
