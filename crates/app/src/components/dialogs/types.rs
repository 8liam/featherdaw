//! Dialog types.

/// Answer to the unsaved changes question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnsavedChoice {
    Save,
    Discard,
}
