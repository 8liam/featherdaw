//! Dialog types.

/// Answer to the unsaved changes question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnsavedChoice {
    Save,
    Discard,
}

/// Section title, then keys and what they do.
pub(super) type Section = (&'static str, &'static [(&'static str, &'static str)]);
