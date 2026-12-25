//! Stem files render several at once and must match files rendered alone.

#![allow(clippy::unwrap_used, reason = "test")]

use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use studio_control::{
    RangeSpec, RenderFile, RenderOptions, SongRenderer, StemJob, StemSettings, TailSpec,
    decode_samples, isolate_track, plan_stems, render_files, render_stems, resolve_range,
    stem_options, stem_tracks,
};
use studio_core::{PPQ, Project, SamplePool, Tick};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportReport, LevelMode};
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{compile_offline, load_project};

const RATE: u32 = 48_000;
const BAR: u64 = PPQ as u64 * 4;

fn demo(name: &str) -> Project {
    let path = format!(
        "{}/../../assets/demo/{name}.osp",
        env!("CARGO_MANIFEST_DIR")
    );
    load_project(Path::new(&path)).unwrap().project
}

fn settings(dir: &Path, range: RangeSpec, level: LevelMode) -> StemSettings {
    StemSettings {
        dir: dir.to_path_buf(),
        name: "Song".to_owned(),
        options: RenderOptions {
            range,
            level,
            ..RenderOptions::new(RATE)
        },
    }
}

fn compiled(job: &StemJob, pool: &SamplePool) -> RenderFile {
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::new(Registry::with_builtins());
    let (song, processors) = compile_offline(&job.project, pool, registry, setup);
    RenderFile {
        path: job.path.clone(),
        song,
        processors,
    }
}

/// Renders the files of `settings` one after another.
fn render_one_by_one(project: &Project, settings: &StemSettings) -> Vec<ExportReport> {
    let (pool, _) = decode_samples(project, RATE);
    let range = resolve_range(project, settings.options.range).unwrap();
    let mut options = settings.options.clone();
    let mut reports = Vec::new();
    for job in plan_stems(project, settings) {
        let go = |_| ControlFlow::Continue(());
        let files = vec![compiled(&job, &pool)];
        let report = render_files(files, &options, range, go).unwrap().unwrap();
        if reports.is_empty() {
            options = stem_options(&options, &report[0]);
        }
        reports.extend(report);
    }
    reports
}

#[test]
fn stems_match_files_rendered_alone() {
    let project = demo("night-drive");
    let range = RangeSpec::Ticks {
        start: Tick(BAR * 16),
        end: Tick(BAR * 18),
    };
    let loud = LevelMode::Loudness {
        lufs: -16.0,
        true_peak_db: -1.0,
    };
    for level in [LevelMode::Off, loud] {
        let (together, alone) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let registry = Arc::new(Registry::with_builtins());
        let report =
            render_stems(&project, registry, &settings(together.path(), range, level)).unwrap();
        let expected = render_one_by_one(&project, &settings(alone.path(), range, level));
        assert!(report.stems.len() > 2);
        assert_eq!(report.stems.len(), expected.len());
        for (stem, expected) in report.stems.iter().zip(&expected) {
            assert_eq!(stem.peak, expected.peak, "{}", stem.name);
            assert_eq!(stem.loudness.gain_db, expected.gain_db, "{}", stem.name);
            let other = alone.path().join(stem.path.file_name().unwrap());
            assert!(
                std::fs::read(&stem.path).unwrap() == std::fs::read(other).unwrap(),
                "{} differs",
                stem.name
            );
        }
    }
}

/// The song and each of its tracks alone, and a renderer for `range`.
fn solos(project: &Project, range: RangeSpec) -> (Vec<Project>, SongRenderer) {
    let registry = Arc::new(Registry::with_builtins());
    let renderer = SongRenderer::new(project, registry, RATE, range, TailSpec::Cut).unwrap();
    let mut projects = vec![project.clone()];
    projects.extend(
        stem_tracks(project)
            .into_iter()
            .map(|track| isolate_track(project, track)),
    );
    (projects, renderer)
}

#[test]
fn solos_rendered_together_match_solos_rendered_alone() {
    let range = RangeSpec::Ticks {
        start: Tick(BAR * 16),
        end: Tick(BAR * 18),
    };
    let (projects, renderer) = solos(&demo("night-drive"), range);
    let together = renderer.render_each(&projects, |audio| audio).unwrap();
    assert_eq!(together.len(), projects.len());
    for (project, together) in projects.iter().zip(&together) {
        assert!(renderer.render(project).unwrap() == *together);
    }
}

#[test]
fn stopping_or_failing_ends_every_file() {
    let project = demo("night-drive");
    let dir = tempfile::tempdir().unwrap();
    let settings = settings(dir.path(), RangeSpec::Song, LevelMode::Off);
    let (pool, _) = decode_samples(&project, RATE);
    let jobs = plan_stems(&project, &settings);
    let files = || -> Vec<RenderFile> { jobs.iter().map(|job| compiled(job, &pool)).collect() };

    let stopped = render_files(files(), &settings.options, None, |_| ControlFlow::Break(()));
    assert_eq!(stopped.unwrap(), None);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);

    let mut broken = files();
    broken[1].path = dir.path().join("missing").join("stem.wav");
    let failed = render_files(broken, &settings.options, None, |share| {
        assert!((0.0..=1.0).contains(&share));
        ControlFlow::Continue(())
    });
    assert!(failed.is_err());
}

/// Prints how long hearing every track of a demo song alone takes.
#[test]
#[ignore = "prints timings"]
fn solo_timing() {
    let range = RangeSpec::Ticks {
        start: Tick(BAR * 16),
        end: Tick(BAR * 20),
    };
    let (projects, renderer) = solos(&demo("black-ice"), range);
    for _ in 0..3 {
        let started = Instant::now();
        for project in &projects {
            renderer.render(project).unwrap();
        }
        let alone = started.elapsed().as_secs_f64();
        let started = Instant::now();
        renderer.render_each(&projects, |audio| audio.peak).unwrap();
        let together = started.elapsed().as_secs_f64();
        let count = projects.len();
        println!("{count} renders: one by one {alone:.2} s, together {together:.2} s");
    }
}

/// Prints how long the stems of a demo song take.
#[test]
#[ignore = "prints timings"]
fn stem_timing() {
    let project = demo("night-drive");
    let dir = tempfile::tempdir().unwrap();
    let settings = settings(dir.path(), RangeSpec::Song, LevelMode::Off);
    for _ in 0..3 {
        let started = Instant::now();
        let files = render_one_by_one(&project, &settings).len();
        let alone = started.elapsed().as_secs_f64();
        let started = Instant::now();
        let registry = Arc::new(Registry::with_builtins());
        render_stems(&project, registry, &settings).unwrap();
        let together = started.elapsed().as_secs_f64();
        println!("{files} files: one by one {alone:.2} s, together {together:.2} s");
    }
}
