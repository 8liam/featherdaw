use super::*;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};

fn knob_param(id: u32, name: &'static str) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        (0.0, 1.0),
        0.5,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )
}

fn controls(layout: &ParamLayout) -> Vec<(String, String)> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| {
            section.rows.iter().flatten().filter_map(|item| match item {
                Item::Control(control) => {
                    Some((section.title.to_string(), control.label.to_string()))
                }
                Item::Display(_) => None,
            })
        })
        .collect()
}

#[test]
fn auto_layout_groups_by_prefix_and_numbered_prefix() {
    let params = vec![
        knob_param(0, "Mix"),
        knob_param(1, "LFO 1 Rate"),
        knob_param(2, "LFO 1 Depth"),
        knob_param(3, "LFO 2 Rate"),
        knob_param(4, "LFO 2 Depth"),
        knob_param(5, "Amp Attack"),
        knob_param(6, "Amp Release"),
        knob_param(7, "Drive Amount"),
    ];
    let (layout, issues) = resolve(&auto_layout(&params), &params);
    assert!(issues.is_empty(), "{issues:?}");
    let found = controls(&layout);
    assert_eq!(found[0], ("General".into(), "Mix".into()));
    assert_eq!(found[1], ("General".into(), "Drive Amount".into()));
    assert!(found.contains(&("LFO 2".into(), "Rate".into())));
    assert!(found.contains(&("Amp".into(), "Release".into())));
    assert_eq!(layout.params().count(), params.len());
}

#[test]
fn resolve_reports_problems_and_keeps_every_param() {
    let params = vec![knob_param(0, "Cutoff"), knob_param(1, "Resonance")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Filter")
                .params(["Cutoff", "Cutoff", "Missing"])
                .row([with_widget("Cutoff", Widget::Toggle)]),
        ],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert!(issues.contains(&LayoutIssue::Duplicate("Cutoff".into())));
    assert!(issues.contains(&LayoutIssue::Unknown("Missing".into())));
    assert!(issues.contains(&LayoutIssue::Unplaced("Resonance".into())));
    let ids: Vec<ParamId> = layout.params().collect();
    assert_eq!(ids, vec![ParamId(0), ParamId(1)]);
    assert_eq!(
        layout.tabs[0].sections.last().map(|s| &*s.title),
        Some("Other")
    );
}

#[test]
fn wrong_widget_falls_back_to_the_kind() {
    let params = vec![knob_param(0, "Mix")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Out").row([with_widget("Mix", Widget::Choice)])],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert_eq!(issues, vec![LayoutIssue::WrongWidget("Mix".into())]);
    let widget = match &layout.tabs[0].sections[0].rows[0][0] {
        Item::Control(control) => Some(control.widget),
        Item::Display(_) => None,
    };
    assert_eq!(widget, Some(Widget::Knob));
}

#[test]
fn prefixes_are_stripped_from_labels() {
    let params = vec![knob_param(0, "Osc A Level"), knob_param(1, "Osc A")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("A")
                .prefix("Osc A ")
                .params(["Osc A Level", "Osc A"]),
        ],
    );
    let (layout, _) = resolve(&spec, &params);
    let labels: Vec<String> = controls(&layout).into_iter().map(|(_, l)| l).collect();
    assert_eq!(labels, vec!["Level".to_owned(), "Osc A".to_owned()]);
}

#[test]
fn envelope_curve_rises_holds_and_falls() {
    let points = envelope_curve(10.0, 200.0, 0.5, 400.0);
    assert_eq!(points.first(), Some(&[0.0, 0.0]));
    let last = points.last().copied().unwrap_or_default();
    assert!((last[0] - 1.0).abs() < 1e-6 && last[1].abs() < 1e-6);
    assert!(points.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
    assert!(points.iter().any(|point| (point[1] - 1.0).abs() < 1e-6));
    assert!(points.iter().all(|point| (0.0..=1.0).contains(&point[1])));
}
