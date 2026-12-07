//! Helpers shared by the apply modules.

use std::borrow::Cow;
use std::collections::HashSet;
use std::hash::Hash;

use crate::edit::types::{Edit, EditLabel};
use crate::error::EditError;

/// The first value of `wanted` that appears twice or is already `existing`.
pub(super) fn first_duplicate<T: Copy + Eq + Hash>(
    existing: impl IntoIterator<Item = T>,
    wanted: impl IntoIterator<Item = T>,
) -> Option<T> {
    let mut seen: HashSet<T> = existing.into_iter().collect();
    wanted.into_iter().find(|id| !seen.insert(*id))
}

/// The first value of `wanted` that is not in `existing`.
pub(super) fn first_missing<T: Copy + Eq + Hash>(
    existing: impl IntoIterator<Item = T>,
    wanted: impl IntoIterator<Item = T>,
) -> Option<T> {
    let known: HashSet<T> = existing.into_iter().collect();
    wanted.into_iter().find(|id| !known.contains(id))
}

pub(super) fn check_insert_index(index: usize, len: usize) -> Result<(), EditError> {
    if index > len {
        return Err(EditError::IndexOutOfRange(index));
    }
    Ok(())
}

/// Wraps the parts of a cascading inverse, applied in the order given.
pub(super) fn compound(label: &'static str, mut edits: Vec<Edit>) -> Edit {
    if edits.len() == 1
        && let Some(only) = edits.pop()
    {
        return only;
    }
    Edit::Batch {
        label: EditLabel(Cow::Borrowed(label)),
        edits,
    }
}
