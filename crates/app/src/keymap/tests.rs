//! No key may mean two things in one place.

use std::collections::{BTreeMap, BTreeSet};

use gpui::{KeyBinding, KeyContext, is_no_action};

use super::key_bindings;

/// The panels of the workspace, with the contexts they switch between.
const PANELS: [&str; 10] = [
    "Toolbar",
    "Browser",
    "ChannelRack",
    "Mixer",
    "AudioEditor",
    "PitchEditor",
    "Playlist",
    "Playlist TypingPiano",
    "PianoRoll",
    "PianoRoll TypingPiano",
];
/// Workspace keys that a panel takes for itself while it has the focus.
const HIDDEN: [(&str, &str); 12] = [
    // Snap, taken for deleting audio and for going back in the browser.
    ("AudioEditor", "backspace"),
    // The audio editor undoes its own edits.
    ("AudioEditor", "primary-shift-z"),
    ("AudioEditor", "primary-z"),
    ("Browser", "backspace"),
    ("Browser", "enter"),
    // Passed on to the workspace while no step is picked.
    ("ChannelRack", "enter"),
    ("ChannelRack", "escape"),
    // Renames what the panel has selected, else the pattern.
    ("Mixer", "f2"),
    // So does the pitch editor.
    ("PitchEditor", "primary-shift-z"),
    ("PitchEditor", "primary-z"),
    ("Playlist", "f2"),
    ("Playlist TypingPiano", "f2"),
];
/// What can hold the focus inside a panel.
const WIDGETS: [&str; 3] = ["Control", "Control Slider", "Input"];

/// Every stack of key contexts the focus can sit in.
fn stacks() -> Vec<Vec<&'static str>> {
    let panels = PANELS.into_iter().map(|panel| vec!["Workspace", panel]);
    let places: Vec<_> = std::iter::once(vec!["Workspace"]).chain(panels).collect();
    let inside = places.iter().flat_map(|place| {
        WIDGETS
            .into_iter()
            .map(|widget| [place.as_slice(), &[widget]].concat())
    });
    let inside: Vec<_> = inside.collect();
    [places, inside].concat()
}

fn keys(binding: &KeyBinding) -> String {
    let keys: Vec<String> = binding
        .keystrokes()
        .iter()
        .map(|key| {
            let held = key.modifiers();
            let (primary, other) = if cfg!(target_os = "macos") {
                (held.platform, held.control)
            } else {
                (held.control, held.platform)
            };
            let names = [
                (primary, "primary-"),
                (other, "other-"),
                (held.alt, "alt-"),
                (held.shift, "shift-"),
            ];
            let held: String = names
                .into_iter()
                .filter_map(|(held, name)| held.then_some(name))
                .collect();
            held + key.key()
        })
        .collect();
    keys.join(" ")
}

/// Bindings that apply in `stack`, by key, each with its depth.
fn active<'a>(
    bindings: &'a [KeyBinding],
    stack: &[&str],
) -> BTreeMap<String, Vec<(usize, &'a KeyBinding)>> {
    let contexts: Vec<KeyContext> = stack
        .iter()
        .map(|context| KeyContext::parse(context).unwrap())
        .collect();
    let mut active: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for binding in bindings {
        let depth = match binding.predicate() {
            Some(predicate) => predicate.depth_of(&contexts),
            None => Some(0),
        };
        if let Some(depth) = depth {
            active
                .entry(keys(binding))
                .or_default()
                .push((depth, binding));
        }
    }
    active
}

#[test]
fn a_key_runs_one_action_in_each_place() {
    let bindings = key_bindings();
    let mut clashes = BTreeSet::new();
    for stack in stacks() {
        for (key, matches) in active(&bindings, &stack) {
            for (index, (depth, first)) in matches.iter().enumerate() {
                for (other, second) in &matches[index + 1..] {
                    if depth == other && !first.action().partial_eq(second.action()) {
                        clashes.insert(format!(
                            "{key} in {stack:?}: {:?} and {:?}",
                            first.action(),
                            second.action()
                        ));
                    }
                }
            }
        }
    }
    assert!(clashes.is_empty(), "{clashes:#?}");
}

#[test]
fn panels_hide_only_the_listed_workspace_keys() {
    let bindings = key_bindings();
    let mut hidden = BTreeSet::new();
    for panel in PANELS {
        for (key, matches) in active(&bindings, &["Workspace", panel]) {
            let deepest = matches.iter().map(|(depth, _)| *depth).max().unwrap_or(0);
            let shadowed = matches
                .iter()
                .any(|(depth, binding)| *depth < deepest && !is_no_action(binding.action()));
            if shadowed {
                hidden.insert((panel, key));
            }
        }
    }
    let hidden: Vec<(&str, &str)> = hidden
        .iter()
        .map(|(panel, key)| (*panel, key.as_str()))
        .collect();
    assert_eq!(hidden, HIDDEN);
}

#[test]
fn every_panel_context_is_known_to_these_tests() {
    let stacks = stacks();
    let bindings = key_bindings();
    for binding in &bindings {
        assert!(
            stacks
                .iter()
                .any(|stack| active(std::slice::from_ref(binding), stack).len() == 1),
            "no listed place uses {} in {:?}",
            keys(binding),
            binding.predicate()
        );
    }
}
