#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

mod common;

use std::sync::Arc;

use studio_control::Session;
use studio_core::{ClipSource, Project};
use studio_mixassist::{
    CrossfadeCurve, OrderStrategy, SetPlanRequest, SetRenderRequest, SetTrackInput,
    apply_plan_in_session, set_build, set_render,
};
use studio_plugin::Registry;

#[test]
fn harmonic_set_builds_and_renders_without_gaps() {
    let dir = tempfile::tempdir().unwrap();
    // Given out of order: D major at 128, C major at 120, G major at 124.
    // C (8B), G (9B) and D (10B) are neighbours on the Camelot wheel.
    let d = common::track(dir.path(), "d.wav", 128.0, 2, 12.0);
    let c = common::track(dir.path(), "c.wav", 120.0, 0, 12.0);
    let g = common::track(dir.path(), "g.wav", 124.0, 7, 12.0);
    let request = SetPlanRequest {
        tracks: [&d, &c, &g]
            .into_iter()
            .map(|path| SetTrackInput {
                path: path.clone(),
                bpm: None,
            })
            .collect(),
        order: OrderStrategy::Harmonic,
        overlap_bars: Some(2.0),
        curve: CrossfadeCurve::BassSwap,
        target_lufs: None,
        master_limiter: None,
        tempo: None,
    };
    let registry = Arc::new(Registry::with_builtins());
    let mut project = Project::new_default();
    let built = set_build(&mut project, Arc::clone(&registry), &request).unwrap();
    let planned = &built.planned;
    eprintln!("{}", planned.summary);

    let camelots: Vec<_> = planned
        .tracks
        .iter()
        .map(|track| track.camelot.clone().unwrap_or_default())
        .collect();
    let order: Vec<_> = planned
        .tracks
        .iter()
        .map(|track| track.path.clone())
        .collect();
    assert!(
        order == [c.clone(), g.clone(), d.clone()] || order == [d.clone(), g.clone(), c.clone()],
        "order {order:?}, keys {camelots:?}"
    );
    assert!(
        planned
            .transitions
            .iter()
            .all(|transition| transition.harmonic)
    );
    assert_eq!(built.applied.stages.len(), planned.plan.stages.len());

    let audio = project
        .playlist
        .clips
        .iter()
        .filter(|clip| matches!(clip.source, ClipSource::Audio { .. }))
        .count();
    assert_eq!(audio, 3);
    // One volume envelope and one bass swap envelope per track.
    assert_eq!(project.automation.len(), 6);

    // The same plan through a headless session, as the MCP server applies it.
    let mut session = Session::new(Arc::clone(&registry));
    let applied = apply_plan_in_session(&mut session, &planned.plan).unwrap();
    assert_eq!(applied.stages.len(), planned.plan.stages.len());
    assert_eq!(session.project().automation.len(), 6);
    assert_eq!(session.project().playlist.clips, project.playlist.clips);

    let path = dir.path().join("set.wav");
    let rendered = set_render(
        &project,
        registry,
        &SetRenderRequest {
            path: path.clone(),
            sample_rate: Some(common::RATE),
        },
    )
    .unwrap();
    eprintln!("{rendered:?}");
    assert!(path.exists());
    assert!(!rendered.clipping);
    assert!(rendered.peak_dbfs < 0.0, "peak {}", rendered.peak_dbfs);
    assert!(
        rendered.silent_gaps.is_empty(),
        "{:?}",
        rendered.silent_gaps
    );
    // Three 12 s tracks with two crossfades of 2 bars each are shorter than 36 s.
    assert!(
        rendered.seconds < 36.0 && rendered.seconds > 24.0,
        "{}",
        rendered.seconds
    );
}
