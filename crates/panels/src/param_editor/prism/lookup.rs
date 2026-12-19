//! Prism parameters found by name. Ids are never assumed: a name the
//! running Prism does not have is simply absent, and its control hides.

use std::collections::HashMap;

use studio_plugin::{ParamDescriptor, ParamKind};

use super::config::ROUTE_BOTH;

/// The parameters of one Prism instance, by name.
pub(super) struct ParamIndex<'a> {
    by_name: HashMap<&'a str, &'a ParamDescriptor>,
}

impl<'a> ParamIndex<'a> {
    pub(super) fn new(params: &'a [ParamDescriptor]) -> Self {
        Self {
            by_name: params
                .iter()
                .map(|param| (param.name.as_ref(), param))
                .collect(),
        }
    }

    /// The parameter called `name`, if this Prism has one.
    pub(super) fn get(&self, name: &str) -> Option<&'a ParamDescriptor> {
        self.by_name.get(name).copied()
    }
}

/// The labels of a choice parameter, or none for other kinds.
pub(super) fn choice_labels(param: &ParamDescriptor) -> Vec<&str> {
    match &param.kind {
        ParamKind::Choice { labels } => labels.iter().map(AsRef::as_ref).collect(),
        _ => Vec::new(),
    }
}

/// The choice index of `value`.
pub(super) fn choice_index(param: &ParamDescriptor, value: f64) -> usize {
    (value - param.min).round().max(0.0) as usize
}

/// Whether a source routed by `label` feeds the filter whose own route
/// label is `filter`.
pub(super) fn routes_to(label: &str, filter: &str) -> bool {
    label == ROUTE_BOTH || label == filter
}

/// The route choice that adds `filter` to the route `labels[current]`, or
/// takes it away, keeping the other `filters` as they are. None when the
/// labels have no such choice.
pub(super) fn toggled_route(
    labels: &[&str],
    current: usize,
    filter: &str,
    filters: &[&str],
) -> Option<usize> {
    let label = labels.get(current)?;
    let wanted: Vec<bool> = filters
        .iter()
        .map(|tag| routes_to(label, tag) != (*tag == filter))
        .collect();
    labels.iter().position(|label| {
        filters
            .iter()
            .zip(&wanted)
            .all(|(tag, want)| routes_to(label, tag) == *want)
    })
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use studio_plugin::{ParamId, ParamKind};

    use super::*;

    fn param(id: u32, name: &'static str, kind: ParamKind) -> ParamDescriptor {
        ParamDescriptor {
            id: ParamId(id),
            name: Cow::Borrowed(name),
            min: 0.0,
            max: 3.0,
            default: 0.0,
            kind,
        }
    }

    fn routes() -> ParamDescriptor {
        param(
            7,
            "A Route",
            ParamKind::Choice {
                labels: ["Filter 1", "Filter 2", "Both", "Direct"]
                    .map(Cow::Borrowed)
                    .into_iter()
                    .collect(),
            },
        )
    }

    #[test]
    fn finds_params_by_name_whatever_their_id() {
        let params = [param(143, "C On", ParamKind::Toggle), routes()];
        let index = ParamIndex::new(&params);
        assert_eq!(index.get("C On").map(|param| param.id), Some(ParamId(143)));
        assert_eq!(index.get("A Route").map(|param| param.id), Some(ParamId(7)));
    }

    #[test]
    fn names_prism_does_not_have_are_missing() {
        let params = [param(0, "A On", ParamKind::Toggle)];
        let index = ParamIndex::new(&params);
        assert!(index.get("C On").is_none());
        assert!(index.get("Macro 1").is_none());
        assert!(index.get("").is_none());
        assert!(ParamIndex::new(&[]).get("A On").is_none());
    }

    #[test]
    fn choice_labels_and_index() {
        let route = routes();
        assert_eq!(
            choice_labels(&route),
            ["Filter 1", "Filter 2", "Both", "Direct"]
        );
        assert_eq!(choice_index(&route, 2.0), 2);
        assert!(choice_labels(&param(0, "A On", ParamKind::Toggle)).is_empty());
    }

    #[test]
    fn route_buttons_add_and_remove_one_filter() {
        let labels = ["Filter 1", "Filter 2", "Both", "Direct"];
        let filters = ["Filter 1", "Filter 2"];
        assert!(routes_to("Both", "Filter 2") && routes_to("Filter 1", "Filter 1"));
        assert!(!routes_to("Direct", "Filter 1") && !routes_to("Filter 2", "Filter 1"));
        // Direct, then Filter 1, then both, then Filter 2, then Direct again.
        assert_eq!(toggled_route(&labels, 3, "Filter 1", &filters), Some(0));
        assert_eq!(toggled_route(&labels, 0, "Filter 2", &filters), Some(2));
        assert_eq!(toggled_route(&labels, 2, "Filter 1", &filters), Some(1));
        assert_eq!(toggled_route(&labels, 1, "Filter 2", &filters), Some(3));
        assert_eq!(toggled_route(&["Filter 1"], 0, "Filter 1", &filters), None);
        assert_eq!(toggled_route(&labels, 9, "Filter 1", &filters), None);
    }
}
