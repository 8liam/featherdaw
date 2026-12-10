#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

mod common;

use std::path::Path;
use std::sync::Arc;

use studio_control::{ChannelSetting, Command, PatternClipSpec, Response, apply};
use studio_core::{ChannelId, Project, Tick};
use studio_mixassist::{
    MixAnalyzeRequest, MixApplyRequest, SetRenderRequest, config::TARGET_MASTER_PEAK_DBFS,
    mix_analyze, mix_apply_suggestions, set_render,
};
use studio_plugin::Registry;

const STEPS: usize = 16;
const TICKS_PER_BAR: u64 = 384;

fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command).unwrap().response
}

/// A sampler channel on master at full channel volume, playing `every`th step.
fn loud_channel(project: &mut Project, sample: &Path, every: usize) -> ChannelId {
    let Response::ChannelAdded { channel, .. } = run(
        project,
        Command::AddSamplerChannel {
            name: None,
            sample: sample.to_path_buf(),
            mixer_track: None,
            root_key: None,
        },
    ) else {
        panic!("no channel");
    };
    run(
        project,
        Command::SetChannel {
            channel,
            setting: ChannelSetting::Volume(1.25),
        },
    );
    let pattern = project.patterns[0].id;
    run(
        project,
        Command::SetSteps {
            pattern,
            channel,
            steps: (0..STEPS).map(|step| step % every == 0).collect(),
            velocity: Some(1.0),
        },
    );
    channel
}

#[test]
fn mix_assistant_tames_a_clipping_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::new_default();
    loud_channel(&mut project, &common::kick(dir.path()), 4);
    loud_channel(&mut project, &common::hat(dir.path()), 2);
    loud_channel(&mut project, &common::tone(dir.path()), 8);
    let pattern = project.patterns[0].id;
    let track = project.playlist.tracks[0].id;
    run(
        &mut project,
        Command::PlacePatternClips {
            clips: (0..2)
                .map(|bar| PatternClipSpec {
                    track,
                    pattern,
                    start: Tick(bar * TICKS_PER_BAR),
                    length: None,
                })
                .collect(),
        },
    );

    let registry = Arc::new(Registry::with_builtins());
    let analyzed = mix_analyze(
        &project,
        Arc::clone(&registry),
        &MixAnalyzeRequest::default(),
    )
    .unwrap();
    eprintln!("{}", analyzed.summary);
    let report = &analyzed.report;
    assert!(report.master_before.clipping, "{:?}", report.master_before);
    assert_eq!(report.tracks.len(), 3);
    let pre = report.master_pre_limiter_after.peak_dbfs;
    assert!(
        pre <= TARGET_MASTER_PEAK_DBFS && pre > TARGET_MASTER_PEAK_DBFS - 1.0,
        "master input peak {pre}"
    );

    mix_apply_suggestions(
        &mut project,
        &MixApplyRequest {
            plan: analyzed.plan.clone(),
        },
    )
    .unwrap();
    // Every channel now has its own insert.
    let routed = project
        .channels
        .iter()
        .filter(|channel| channel.mixer_track.0 != 0)
        .count();
    assert_eq!(routed, 3);

    let rendered = set_render(
        &project,
        registry,
        &SetRenderRequest {
            path: dir.path().join("mixed.wav"),
            sample_rate: Some(common::RATE),
        },
    )
    .unwrap();
    assert!(!rendered.clipping);
    assert!(rendered.peak_dbfs < -0.5, "peak {}", rendered.peak_dbfs);
    assert!(
        (rendered.peak_dbfs - report.master_after.peak_dbfs).abs() < 1.0,
        "applied {} vs planned {}",
        rendered.peak_dbfs,
        report.master_after.peak_dbfs
    );
}
