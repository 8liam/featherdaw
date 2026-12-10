//! Readable key names for the palette and the sheet.

use gpui::{KeyBinding, KeybindingKeystroke};

use super::config::*;

fn key_name(key: &str) -> String {
    if let Some((_, name)) = KEY_NAMES.iter().find(|(gpui_name, _)| *gpui_name == key) {
        return (*name).to_owned();
    }
    let mut chars = key.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn keystroke_label(keystroke: &KeybindingKeystroke) -> String {
    let modifiers = keystroke.modifiers();
    let platform = modifiers.platform.then_some(PLATFORM_KEY);
    let names = if cfg!(target_os = "macos") {
        [
            platform,
            modifiers.control.then_some(CONTROL_KEY),
            modifiers.alt.then_some(ALT_KEY),
            modifiers.shift.then_some(SHIFT_KEY),
        ]
    } else {
        [
            modifiers.control.then_some(CONTROL_KEY),
            modifiers.alt.then_some(ALT_KEY),
            modifiers.shift.then_some(SHIFT_KEY),
            platform,
        ]
    };
    names
        .into_iter()
        .flatten()
        .map(str::to_owned)
        .chain([key_name(keystroke.key())])
        .collect::<Vec<_>>()
        .join(MODIFIER_JOIN)
}

/// The keys of a binding, such as `Cmd+Shift+S`.
pub(super) fn binding_label(binding: &KeyBinding) -> String {
    binding
        .keystrokes()
        .iter()
        .map(keystroke_label)
        .collect::<Vec<_>>()
        .join(CHORD_SEPARATOR)
}

/// The keys of a binding the same way on every platform, with `primary` for
/// Cmd on macOS and Ctrl elsewhere, such as `primary-shift-s`.
pub(super) fn canonical_keys(binding: &KeyBinding) -> String {
    binding
        .keystrokes()
        .iter()
        .map(|keystroke| {
            let modifiers = keystroke.modifiers();
            let (primary, other) = if cfg!(target_os = "macos") {
                (modifiers.platform, modifiers.control)
            } else {
                (modifiers.control, modifiers.platform)
            };
            [
                (primary, CANONICAL_PRIMARY),
                (other, CANONICAL_OTHER),
                (modifiers.alt, CANONICAL_ALT),
                (modifiers.shift, CANONICAL_SHIFT),
            ]
            .into_iter()
            .filter_map(|(held, name)| held.then_some(name))
            .chain([keystroke.key()])
            .collect::<Vec<_>>()
            .join(CANONICAL_JOIN)
        })
        .collect::<Vec<_>>()
        .join(CHORD_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use gpui::KeyBinding;
    use studio_state::actions::Save;

    use super::*;

    fn label(keys: &'static str) -> String {
        binding_label(&KeyBinding::new(keys, Save, None))
    }

    #[test]
    fn modifiers_and_keys_read_like_the_menus() {
        let primary = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        assert_eq!(
            label(studio_ui::primary_shortcut!("shift-s")),
            format!("{primary}+Shift+S")
        );
        assert_eq!(label("f5"), "F5");
        assert_eq!(label("space"), "Space");
        assert_eq!(label("="), "=");
        assert_eq!(label("escape"), "Esc");
    }

    #[test]
    fn canonical_keys_hide_the_platform() {
        let binding = KeyBinding::new(studio_ui::primary_shortcut!("shift-s"), Save, None);
        assert_eq!(canonical_keys(&binding), "primary-shift-s");
        assert_eq!(
            canonical_keys(&KeyBinding::new("alt-up", Save, None)),
            "alt-up"
        );
    }
}
