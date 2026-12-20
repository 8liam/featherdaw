//! The app's color theme as the user picks it. The palettes live in studio-ui.

use serde::{Deserialize, Serialize};

/// A theme the user can pick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Neutral dark panels.
    #[default]
    Dark,
    /// Light panels with dark text.
    Light,
    /// Slate panels, the closest to the first openstudio look.
    Classic,
    /// Deep teal panels.
    Lagoon,
    /// Dark or Light, whichever the operating system uses now.
    System,
}

impl ThemeChoice {
    /// Every choice, in menu order.
    pub const ALL: [Self; 5] = [
        Self::Dark,
        Self::Light,
        Self::Classic,
        Self::Lagoon,
        Self::System,
    ];
}
