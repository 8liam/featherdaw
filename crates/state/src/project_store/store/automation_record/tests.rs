use std::borrow::Cow;
use std::sync::Arc;

use gpui::AppContext as _;
use studio_core::{AutomationTarget, EditLabel, MixerAutomation, MixerTrackIndex, value_at};
use studio_plugin::{ProcessSetup, Registry};

use super::*;

fn host() -> ProcessorHost {
    ProcessorHost::new(
        Arc::new(Registry::with_builtins()),
        ProcessSetup {
            sample_rate: 48_000,
            max_block_frames: 512,
        },
    )
}

const PAN: AutomationTarget = AutomationTarget::MixerTrack {
    track: MixerTrackIndex(1),
    param: MixerAutomation::Pan,
};

fn moves(points: &[(u64, f64)]) -> Vec<AutomationCapture> {
    points
        .iter()
        .map(|&(time, plain)| AutomationCapture {
            target: PAN,
            time: Tick(time),
            plain,
        })
        .collect()
}

fn apply(store: &mut ProjectStore, edits: Vec<Edit>, cx: &mut gpui::Context<ProjectStore>) {
    store
        .apply(
            Edit::Batch {
                label: EditLabel(Cow::Borrowed("Record")),
                edits,
            },
            cx,
        )
        .unwrap();
}

#[gpui::test]
fn first_recording_creates_an_envelope_and_clip(cx: &mut gpui::TestAppContext) {
    let store = cx.new(ProjectStore::new);
    store.update(cx, |store, cx| {
        // Pan from left to right over a bar, sampled densely.
        let ramp: Vec<_> = (0..=96).map(|t| (384 + t * 4, t as f64 / 48.0 - 1.0)).collect();
        let edits = store.recorded_automation_edits(&moves(&ramp), &host());
        apply(store, edits, cx);
        let project = store.project();
        let automation = project.automation.iter().find(|a| a.target == PAN).unwrap();
        // A straight ramp thins down to its two ends.
        assert_eq!(automation.points.len(), 2);
        assert_eq!(automation.points[0].time, Tick(0));
        assert_eq!(automation.points[1].time, Tick(384));
        assert!((automation.points[0].value - 0.0).abs() < 1e-6);
        assert!((automation.points[1].value - 1.0).abs() < 1e-6);
        let clip = project
            .playlist
            .clips
            .iter()
            .find(|clip| matches!(clip.source, ClipSource::Automation { automation: id, .. } if id == automation.id))
            .unwrap();
        assert_eq!(clip.start, Tick(384));
        assert!(clip.length.0 >= 385);
    });
}

#[gpui::test]
fn later_recording_overwrites_only_its_range(cx: &mut gpui::TestAppContext) {
    let store = cx.new(ProjectStore::new);
    store.update(cx, |store, cx| {
        let first = store.recorded_automation_edits(&moves(&[(0, -1.0), (1000, 1.0)]), &host());
        apply(store, first, cx);
        let before = store.project().automation[0].points.clone();
        let second = store.recorded_automation_edits(&moves(&[(400, 0.0), (500, 0.0)]), &host());
        apply(store, second, cx);
        assert_eq!(store.project().automation.len(), 1);
        let points = &store.project().automation[0].points;
        let near = |time: f64, other: &[studio_core::AutomationPoint]| {
            (value_at(points, time).unwrap() - value_at(other, time).unwrap()).abs() < 1e-5
        };
        assert!(near(100.0, &before));
        assert!(near(900.0, &before));
        assert!((value_at(points, 450.0).unwrap() - 0.5).abs() < 1e-6);
    });
}

#[gpui::test]
fn recording_past_the_clip_grows_it_to_whole_bars(cx: &mut gpui::TestAppContext) {
    let store = cx.new(ProjectStore::new);
    store.update(cx, |store, cx| {
        let first = store.recorded_automation_edits(&moves(&[(0, -1.0), (10, 1.0)]), &host());
        apply(store, first, cx);
        let bar = ticks_per_bar(store.project().time_signature).0;
        let far = bar * 6 + 5;
        let second =
            store.recorded_automation_edits(&moves(&[(far - 10, 0.0), (far, 0.5)]), &host());
        apply(store, second, cx);
        let clip = store
            .project()
            .playlist
            .clips
            .iter()
            .find(|clip| matches!(clip.source, ClipSource::Automation { .. }))
            .unwrap();
        assert_eq!(clip.length, Tick(bar * 7));
    });
}

#[gpui::test]
fn each_loop_pass_overwrites_the_last(cx: &mut gpui::TestAppContext) {
    let store = cx.new(ProjectStore::new);
    store.update(cx, |store, cx| {
        let looped = moves(&[(0, -1.0), (100, -1.0), (0, 1.0), (100, 1.0)]);
        let edits = store.recorded_automation_edits(&looped, &host());
        apply(store, edits, cx);
        let points = &store.project().automation[0].points;
        assert_eq!(value_at(points, 50.0), Some(1.0));
    });
}
