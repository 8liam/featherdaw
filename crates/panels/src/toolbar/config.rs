//! Toolbar labels and layout constants.

use std::time::Duration;

use gpui::component::IconName;
use studio_core::{PanelKind, Snap};

pub(crate) const KEY_CONTEXT: &str = "Toolbar";
pub(crate) const HINT_WIDTH: f32 = 120.0;
pub(crate) const PATTERN_WIDTH: f32 = 130.0;
pub(crate) const SNAP_WIDTH: f32 = 108.0;
pub(crate) const MENU_HEIGHT: f32 = 320.0;
pub(crate) const POSITION_CHARS: usize = 10;
pub(crate) const TIME_CHARS: usize = 8;
/// Fits the bar and time displays side by side.
pub(crate) const POSITION_WIDTH: f32 = 196.0;
pub(crate) const POSITION_HINT: &str = "Song position in bars, beats and ticks";
pub(crate) const TIME_HINT: &str = "Song time in minutes and seconds";
/// Song time shows hundredths of a second.
pub(crate) const TIME_PRECISION: u64 = 100;
pub(crate) const SECONDS_PER_MINUTE: u64 = 60;
pub(crate) const POSITION_HEIGHT: f32 = 26.0;
pub(crate) const CPU_REFRESH: Duration = Duration::from_millis(250);
pub(crate) const CPU_WIDTH: f32 = 52.0;
pub(crate) const CPU_HEIGHT: f32 = 28.0;
pub(crate) const TEMPO_PRECISION: i64 = 1_000;
pub(crate) const TIME_SIGNATURE_SEPARATOR: &str = "/";
pub(crate) const NUMERATOR_HINT: &str = "Beats per bar. Drag or click to change.";
pub(crate) const DENOMINATOR_HINT: &str = "Beat unit. Drag or click to change.";
/// Common signatures offered on right-click, as `numerator/denominator`.
pub(crate) const TIME_SIGNATURE_PRESETS: [&str; 8] =
    ["2/4", "3/4", "4/4", "5/4", "6/8", "7/8", "9/8", "12/8"];
pub(crate) const NO_PATTERN: &str = "No pattern";
pub(crate) const SNAP_OPTIONS: [(Snap, &str); 7] = [
    (Snap::None, "None"),
    (Snap::Line, "Line"),
    (Snap::QuarterStep, "1/4 step"),
    (Snap::HalfStep, "1/2 step"),
    (Snap::Step, "Step"),
    (Snap::Beat, "Beat"),
    (Snap::Bar, "Bar"),
];

pub(crate) const PLAYLIST_SHORTCUT: (PanelKind, &str, IconName) = (
    PanelKind::Playlist,
    "Playlist (F5)",
    IconName::GalleryVerticalEnd,
);
pub(crate) const PIANO_ROLL_SHORTCUT: (PanelKind, &str, IconName) = (
    PanelKind::PianoRoll,
    "Piano roll (F7)",
    IconName::PanelRight,
);
pub(crate) const CHANNEL_RACK_SHORTCUT: (PanelKind, &str, IconName) = (
    PanelKind::ChannelRack,
    "Channel rack (F6)",
    IconName::LayoutDashboard,
);
pub(crate) const MIXER_SHORTCUT: (PanelKind, &str, IconName) =
    (PanelKind::Mixer, "Mixer (F9)", IconName::Settings2);
#[cfg(target_os = "macos")]
pub(crate) const BROWSER_SHORTCUT: (PanelKind, &str, IconName) =
    (PanelKind::Browser, "Browser (Opt+F8)", IconName::FolderOpen);

#[cfg(target_os = "linux")]
pub(crate) const BROWSER_SHORTCUT: (PanelKind, &str, IconName) =
    (PanelKind::Browser, "Browser (F8)", IconName::FolderOpen);
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) const BROWSER_SHORTCUT: (PanelKind, &str, IconName) =
    (PanelKind::Browser, "Browser (Alt+F8)", IconName::FolderOpen);
