//! Random edit sequences against undo, redo, the song compiler and files.
//!
//! Each case applies random edits to a default project. After every edit
//! the project must pass the loader's checks unchanged and compile. A
//! failed edit must leave the project as it was. At random points the
//! project is saved and loaded back, and must come back equal. At the end
//! every edit is undone, which must give the start project back, and redone,
//! which must give the end project back. Whenever the history says the
//! project is clean, it must equal the project as last saved.
//!
//! `FEATHERDAW_FUZZ_CASES` raises the number of cases (default 64) and
//! `FEATHERDAW_FUZZ_SEED` runs one seed, as printed by a failure.

#![allow(clippy::panic, reason = "test helpers report failures")]

mod generate;

use studio_core::{Project, SamplePool, TakeSource};

use super::*;
use crate::io::load::{keep_live_pitch_edits, validate_project};
use crate::processors::ProcessorSlots;
use crate::{compile_song, load_project, save_project};
use generate::Rng;

/// Cases run when `FEATHERDAW_FUZZ_CASES` is not set.
const DEFAULT_CASES: u64 = 64;
/// Edits per case. Below `HISTORY_LIMIT`, so every edit can be undone.
const STEPS: usize = 120;
/// Out of 100, how often a step undoes or redoes instead of editing.
const HISTORY_STEP_PERCENT: u64 = 10;
/// Out of 100, how often a step saves and loads the project.
const ROUND_TRIP_PERCENT: u64 = 4;
/// Mixed into the case number to get its seed.
const SEED_BASE: u64 = 0xFEA7_DA00;
const CASES_VAR: &str = "FEATHERDAW_FUZZ_CASES";
const SEED_VAR: &str = "FEATHERDAW_FUZZ_SEED";

#[test]
fn random_edits_undo_redo_and_round_trip() {
    if let Some(seed) = env_number(SEED_VAR) {
        run_case(seed);
        return;
    }
    let cases = env_number(CASES_VAR).unwrap_or(DEFAULT_CASES);
    for case in 0..cases {
        run_case(SEED_BASE ^ case);
    }
}

fn env_number(name: &str) -> Option<u64> {
    let value = std::env::var(name).ok()?;
    let value = value.trim();
    match value.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    }
}

fn run_case(seed: u64) {
    let mut rng = Rng::new(seed);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("fuzz.osp");
    let mut project = Project::new_default();
    let start = project.clone();
    let mut history = History::default();
    history.mark_clean();
    // The project as last saved, which a clean history must match.
    let mut saved = project.clone();
    let mut log: Vec<String> = Vec::new();
    for step in 0..STEPS {
        // A state the project must still be in after this step, if any.
        let mut unchanged: Option<(Project, &str)> = None;
        if rng.chance(HISTORY_STEP_PERCENT) {
            let undo = rng.chance(60);
            let before = project.clone();
            let result = if undo {
                history.undo(&mut project)
            } else {
                history.redo(&mut project)
            };
            let name = if undo { "undo" } else { "redo" };
            match result {
                Ok(None) => unchanged = Some((before, "an empty history step")),
                Ok(Some(label)) => log.push(format!("{name} {}", label.0)),
                Err(error) => log.push(format!("{name} FAILED: {error}")),
            }
        } else {
            let edit = generate::edit(&mut rng, &mut project);
            let before = project.clone();
            let entry = format!("{edit:?}");
            match studio_core::apply(&mut project, edit.clone()) {
                Ok(inverse) => {
                    history.record(edit.label(), inverse);
                    log.push(format!("ok {entry}"));
                }
                Err(error) => {
                    log.push(format!("err {error}: {entry}"));
                    unchanged = Some((before, "a failed edit"));
                }
            }
        }
        let context = || format!("seed {seed:#x}, step {step}\n{}", log.join("\n"));
        if log.last().is_some_and(|entry| entry.contains("FAILED")) {
            panic!("history step failed\n{}", context());
        }
        if let Some((before, what)) = &unchanged {
            assert_same(&project, before, what, &context);
        }
        check(&project, &context);
        if history.is_clean() {
            assert_same(&project, &saved, "a clean history", &context);
        }
        if rng.chance(ROUND_TRIP_PERCENT) {
            round_trip(&project, &file, &context);
            history.mark_clean();
            saved = project.clone();
        }
    }
    let context = || format!("seed {seed:#x}, end\n{}", log.join("\n"));
    let end = project.clone();
    let mut undone = 0;
    while history
        .undo(&mut project)
        .unwrap_or_else(|error| panic!("undo failed: {error}\n{}", context()))
        .is_some()
    {
        undone += 1;
        check(&project, &context);
    }
    assert_same(&project, &start, "undoing every edit", &context);
    for _ in 0..undone {
        history
            .redo(&mut project)
            .unwrap_or_else(|error| panic!("redo failed: {error}\n{}", context()));
    }
    assert_same(&project, &end, "redoing every edit", &context);
}

/// The loader accepts the project and has nothing to repair, and it compiles.
fn check(project: &Project, context: &dyn Fn() -> String) {
    let mut checked = project.clone();
    if let Err(error) = validate_project(&mut checked) {
        panic!("project fails the loader's checks: {error}\n{}", context());
    }
    assert_same(&checked, project, "the loader's repairs", context);
    compile_song(project, &SamplePool::new(), &ProcessorSlots::default());
}

fn round_trip(project: &Project, file: &std::path::Path, context: &dyn Fn() -> String) {
    save_project(project, file)
        .unwrap_or_else(|error| panic!("save failed: {error}\n{}", context()));
    let loaded = load_project(file)
        .unwrap_or_else(|error| panic!("load failed: {error}\n{}", context()))
        .project;
    // Saving fills in paths relative to the file; the editor has none.
    let mut loaded = loaded;
    for sample in &mut loaded.samples {
        sample.relative_path = None;
    }
    // Loading drops the note edits that no clip can use any more.
    let mut expected = project.clone();
    keep_live_pitch_edits(&mut expected);
    assert_same(&loaded, &expected, "a save and load", context);
}

/// `actual` equals `expected` apart from the id counter, which only grows,
/// and the active note take's copy, which is stale by design: switching
/// takes stores the pattern's notes there, and switching back keeps them.
fn assert_same(actual: &Project, expected: &Project, what: &str, context: &dyn Fn() -> String) {
    let mut actual = comparable(actual);
    let expected = comparable(expected);
    actual.restore_id_counter(expected.id_counter());
    if actual != expected {
        panic!(
            "{what} changed the project\n{}\n{}",
            first_difference(&actual, &expected),
            context()
        );
    }
}

/// The first top-level field that differs, to keep failures readable.
fn first_difference(actual: &Project, expected: &Project) -> String {
    let fields = [
        (
            "channels",
            format!("{:?}", actual.channels),
            format!("{:?}", expected.channels),
        ),
        (
            "patterns",
            format!("{:?}", actual.patterns),
            format!("{:?}", expected.patterns),
        ),
        (
            "playlist",
            format!("{:?}", actual.playlist),
            format!("{:?}", expected.playlist),
        ),
        (
            "automation",
            format!("{:?}", actual.automation),
            format!("{:?}", expected.automation),
        ),
        (
            "mixer",
            format!("{:?}", actual.mixer),
            format!("{:?}", expected.mixer),
        ),
        (
            "controllers",
            format!("{:?}", actual.controllers),
            format!("{:?}", expected.controllers),
        ),
        (
            "samples",
            format!("{:?}", actual.samples),
            format!("{:?}", expected.samples),
        ),
        (
            "takes",
            format!("{:?}", actual.takes),
            format!("{:?}", expected.takes),
        ),
        (
            "pitch edits",
            format!("{:?}", actual.pitch_edits),
            format!("{:?}", expected.pitch_edits),
        ),
        (
            "links",
            format!("{:?}", actual.controller_links),
            format!("{:?}", expected.controller_links),
        ),
    ];
    fields.into_iter().find(|(_, a, b)| a != b).map_or_else(
        || "other fields differ".to_owned(),
        |(name, a, b)| format!("{name}:\n  got      {a}\n  expected {b}"),
    )
}

fn comparable(project: &Project) -> Project {
    let mut project = project.clone();
    for group in &mut project.takes {
        if let TakeSource::Notes { takes, .. } = &mut group.source
            && let Some(active) = takes.get_mut(group.active as usize)
        {
            active.lanes.clear();
        }
    }
    project
}
