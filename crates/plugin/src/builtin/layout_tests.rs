//! Every built-in editor layout places every parameter once.

use std::collections::HashSet;

use crate::layout::{Display, Item, LayoutIssue, resolve};
use crate::param::ParamId;
use crate::state::ProcessorState;

#[test]
fn hand_written_layouts_resolve_without_issues() {
    let mut written = 0;
    for factory in super::factories() {
        let id = factory.info().id.clone();
        let Some(spec) = super::layout_spec(id.as_str()) else {
            continue;
        };
        written += 1;
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params = instance.controller.params();
        let (layout, issues) = resolve(&spec, params);
        assert_eq!(issues, Vec::<LayoutIssue>::new(), "{id}");
        let placed: Vec<ParamId> = layout.params().collect();
        let unique: HashSet<ParamId> = placed.iter().copied().collect();
        assert_eq!(placed.len(), params.len(), "{id}");
        assert_eq!(unique.len(), params.len(), "{id}");
        let again: Vec<ParamId> = resolve(&spec, params).0.params().collect();
        assert_eq!(placed, again, "{id}");
    }
    assert_eq!(written, 29);
}

#[test]
fn every_builtin_gets_a_complete_layout() {
    for factory in super::factories() {
        let id = factory.info().id.clone();
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params = instance.controller.params();
        let layout = super::editor_layout(id.as_str(), params);
        let placed: HashSet<ParamId> = layout.params().collect();
        let all: HashSet<ParamId> = params.iter().map(|param| param.id).collect();
        assert_eq!(placed, all, "{id}");
        assert!(!layout.tabs.is_empty(), "{id}");
    }
}

#[test]
fn shift_curves_follow_the_default_shapes() {
    let factory = super::factories()
        .into_iter()
        .find(|factory| factory.info().id.as_str() == super::SHIFT_ID)
        .expect("shift is registered");
    let instance = factory
        .create(&ProcessorState::default())
        .expect("shift builds");
    let params = instance.controller.params().to_vec();
    let value = |id: ParamId| {
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let layout = super::editor_layout(super::SHIFT_ID, &params);
    let curves: Vec<_> = layout.tabs[0]
        .sections
        .iter()
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(Display::Curve(draw)) => Some(draw(&value)),
            _ => None,
        })
        .collect();
    assert_eq!(curves.len(), 2);
    for points in &curves {
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    // The neutral volume shape is full volume all the way.
    assert!(curves[1].iter().all(|[_, y]| (*y - 1.0).abs() < 1e-3));
}
