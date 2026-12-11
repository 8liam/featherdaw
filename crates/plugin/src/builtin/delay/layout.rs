//! The delay's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Time").params(["Time", "Sync", "Ping-pong"]),
            SectionSpec::new("Feedback").prefix("Feedback ").params([
                "Feedback",
                "Feedback low-pass",
                "Feedback high-pass",
            ]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
