//! The layout of a processor that has none of its own: parameters grouped
//! by the first word of their names, or the first two when the second is a
//! number, as in "LFO 2 Rate".

use super::config::{AUTO_ROW, GENERAL_TITLE, MAIN_TAB, MEDIUM_UP_TO, NARROW_UP_TO};
use super::spec::{LayoutSpec, SectionSpec, param};
use super::types::LayoutWidth;
use crate::param::ParamDescriptor;

/// The group prefix of a name, with its trailing space, or `None` for a
/// one-word name.
fn group_of(name: &str) -> Option<String> {
    let mut words = name.split_whitespace();
    let first = words.next()?;
    let second = words.next()?;
    // A name of exactly two words keeps its first word only when more follow
    // the number, so "Osc 1 Level" groups but "Stage 2" stays whole.
    if second.chars().all(|c| c.is_ascii_digit()) {
        return words.next().map(|_| format!("{first} {second} "));
    }
    Some(format!("{first} "))
}

/// Groups `params` into sections in first-seen order. Groups of one join a
/// "General" section at the front.
pub fn auto_layout(params: &[ParamDescriptor]) -> LayoutSpec {
    let mut groups: Vec<(Option<String>, Vec<&ParamDescriptor>)> = Vec::new();
    for descriptor in params {
        let group = group_of(&descriptor.name);
        match groups.iter_mut().find(|(prefix, _)| *prefix == group) {
            Some((_, members)) => members.push(descriptor),
            None => groups.push((group, vec![descriptor])),
        }
    }
    let (singles, named): (Vec<_>, Vec<_>) = groups
        .into_iter()
        .partition(|(prefix, members)| prefix.is_none() || members.len() == 1);
    let general: Vec<&ParamDescriptor> = singles
        .into_iter()
        .flat_map(|(_, members)| members)
        .collect();
    let mut sections = Vec::new();
    if !general.is_empty() {
        sections.push(rows(SectionSpec::new(GENERAL_TITLE), &general));
    }
    for (prefix, members) in named {
        let prefix = prefix.unwrap_or_default();
        let section = SectionSpec::new(prefix.trim_end().to_owned()).prefix(prefix);
        sections.push(rows(section, &members));
    }
    let width = match params.len() {
        count if count <= NARROW_UP_TO => LayoutWidth::Narrow,
        count if count <= MEDIUM_UP_TO => LayoutWidth::Medium,
        _ => LayoutWidth::Wide,
    };
    let mut spec = LayoutSpec::new(width).tab(MAIN_TAB, sections);
    spec.keep_names = true;
    spec
}

fn rows(mut section: SectionSpec, members: &[&ParamDescriptor]) -> SectionSpec {
    for chunk in members.chunks(AUTO_ROW) {
        section = section.row(chunk.iter().map(|member| param(member.name.clone())));
    }
    section
}
