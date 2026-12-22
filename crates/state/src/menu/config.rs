//! The main menu in FL Studio's order, limited to what FeatherDAW can do.

use studio_project::BuiltinTemplate;

use super::types::{MenuCommand as C, MenuEntry, MenuItemSpec, MenuSpec, Toggle};
use crate::types::SettingsTab;

/// Settings tab names, in strip order.
pub(crate) const TAB_MIDI: &str = "MIDI";
pub(crate) const TAB_AUDIO: &str = "Audio";
pub(crate) const TAB_GENERAL: &str = "General";
pub(crate) const TAB_FILE: &str = "File";
pub(crate) const TAB_PROJECT: &str = "Project";
pub(crate) const TAB_INFO: &str = "Info";
pub(crate) const TAB_ABOUT: &str = "About";
pub(crate) const TAB_APPEARANCE: &str = "Appearance";

#[cfg(target_os = "macos")]
const SNAP_KEY: &str = "Delete";
#[cfg(not(target_os = "macos"))]
const SNAP_KEY: &str = "Backspace";
#[cfg(target_os = "linux")]
const BROWSER_KEY: &str = "F8";
#[cfg(not(target_os = "linux"))]
const BROWSER_KEY: &str = "Opt+F8";

const fn item(label: &'static str, command: C) -> MenuEntry {
    MenuEntry::Item(MenuItemSpec {
        label,
        command,
        key: None,
        toggle: None,
    })
}

const fn keyed(label: &'static str, key: &'static str, command: C) -> MenuEntry {
    MenuEntry::Item(MenuItemSpec {
        label,
        command,
        key: Some(key),
        toggle: None,
    })
}

const fn switch(
    label: &'static str,
    key: Option<&'static str>,
    command: C,
    toggle: Toggle,
) -> MenuEntry {
    MenuEntry::Item(MenuItemSpec {
        label,
        command,
        key,
        toggle: Some(toggle),
    })
}

const fn template(template: BuiltinTemplate) -> MenuEntry {
    item(template.name(), C::NewFromTemplate(template))
}

const SEP: MenuEntry = MenuEntry::Separator;

/// Label of the item that empties the recent projects list.
pub const CLEAR_RECENT: &str = "Clear list";

const FILE: MenuSpec = MenuSpec {
    label: "File",
    entries: &[
        MenuEntry::Submenu(MenuSpec {
            label: "New from template",
            entries: &[
                template(BuiltinTemplate::Empty),
                template(BuiltinTemplate::Basic),
                template(BuiltinTemplate::Trap),
                template(BuiltinTemplate::House),
                template(BuiltinTemplate::HipHop),
                SEP,
                item("User template...", C::NewFromUserTemplate),
            ],
        }),
        item("Open...", C::Open),
        item("Open zipped project...", C::OpenPackage),
        SEP,
        item("Save", C::Save),
        item("Save as...", C::SaveAs),
        item("Save new version", C::SaveNewVersion),
        item("Save as template...", C::SaveAsTemplate),
        SEP,
        MenuEntry::Submenu(MenuSpec {
            label: "Export",
            entries: &[
                item("Wave file...", C::ExportWav),
                item("Wave file (24-bit)...", C::ExportWav24),
                item("MIDI file...", C::ExportMidi),
                item("Zipped loop package...", C::ExportPackage),
            ],
        }),
        MenuEntry::Submenu(MenuSpec {
            label: "Import",
            entries: &[
                item("MIDI file...", C::ImportMidi),
                item("MIDI file into piano roll...", C::ImportMidiPianoRoll),
            ],
        }),
        SEP,
        MenuEntry::RecentProjects("Recent projects"),
    ],
};

const EDIT: MenuSpec = MenuSpec {
    label: "Edit",
    entries: &[
        item("Undo", C::Undo),
        item("Step back", C::UndoStep),
        item("Redo", C::Redo),
    ],
};

const ADD: MenuSpec = MenuSpec {
    label: "Add",
    entries: &[
        item("Channel", C::AddChannel),
        item("Playlist track", C::AddPlaylistTrack),
        SEP,
        item("Plugin picker", C::PluginPicker),
        item("Manage plugins...", C::ManagePlugins),
    ],
};

const PATTERNS: MenuSpec = MenuSpec {
    label: "Patterns",
    entries: &[
        keyed("Find next empty...", "F4", C::NextEmptyPatternNamed),
        keyed("Find next empty, no naming", "Cmd+F4", C::NextEmptyPattern),
        keyed("Find first empty", "Shift+F4", C::FirstEmptyPattern),
        keyed("Rename...", "F2", C::RenamePattern),
        item("Clone", C::ClonePattern),
        SEP,
        // Keyed, so the native menu takes no key equivalent: these keys must
        // reach a focused text input.
        keyed("Insert one", "Cmd+Shift+Insert", C::InsertPattern),
        keyed("Delete", "Cmd+Shift+Delete", C::DeletePattern),
        keyed("Move up", "Cmd+Shift+Up", C::MovePatternUp),
        keyed("Move down", "Cmd+Shift+Down", C::MovePatternDown),
        SEP,
        keyed("Next pattern", "=", C::NextPattern),
        keyed("Previous pattern", "-", C::PrevPattern),
    ],
};

const VIEW: MenuSpec = MenuSpec {
    label: "View",
    entries: &[
        keyed("Playlist", "F5", C::Playlist),
        keyed("Piano roll", "F7", C::PianoRoll),
        keyed("Channel rack", "F6", C::ChannelRack),
        keyed("Mixer", "F9", C::Mixer),
        keyed("Browser", BROWSER_KEY, C::Browser),
        keyed("Performance mode", "Shift+F5", C::Performance),
        SEP,
        keyed("Maximize playlist", "Return", C::Maximize),
        keyed("Close all windows", "F12", C::CloseAll),
        item("Minimize", C::Minimize),
        SEP,
        item("Debug overlay", C::DebugOverlay),
    ],
};

const OPTIONS: MenuSpec = MenuSpec {
    label: "Options",
    entries: &[
        keyed("MIDI settings...", "F10", C::Settings(SettingsTab::Midi)),
        item("Audio settings...", C::Settings(SettingsTab::Audio)),
        item("General settings...", C::Settings(SettingsTab::General)),
        item("File settings...", C::Settings(SettingsTab::File)),
        SEP,
        keyed("Project info...", "F11", C::Settings(SettingsTab::Info)),
        item(
            "Project general settings...",
            C::Settings(SettingsTab::Project),
        ),
        SEP,
        switch(
            "Typing keyboard to piano",
            None,
            C::TypingPiano,
            Toggle::TypingPiano,
        ),
        switch("Metronome", None, C::Metronome, Toggle::Metronome),
        switch("Recording precount", None, C::CountIn, Toggle::CountIn),
        SEP,
        keyed("Play / stop", "Space", C::PlayStop),
        switch("Song mode", Some("L"), C::SongMode, Toggle::SongMode),
        switch("Snap to grid", Some(SNAP_KEY), C::Snap, Toggle::Snap),
    ],
};

const TOOLS: MenuSpec = MenuSpec {
    label: "Tools",
    entries: &[
        item("Stop sound", C::Panic),
        item("Restart audio", C::RestartAudio),
        SEP,
        item("Dump score log to selected pattern", C::DumpScoreLog),
        SEP,
        item("Last tweaked: link to controller...", C::LinkLastTweaked),
        item("Controller links...", C::ControllerLinks),
        SEP,
        item("Command palette", C::CommandPalette),
    ],
};

const HELP: MenuSpec = MenuSpec {
    label: "Help",
    entries: &[
        keyed("Keyboard shortcuts", "F1", C::Help),
        item("Open demo song", C::Demo),
        SEP,
        item("About", C::Settings(SettingsTab::About)),
    ],
};

/// The main menu, as FL orders it: File, Edit, Add, Patterns, View, Options,
/// Tools, Help.
pub const MAIN_MENU: [MenuSpec; 8] = [FILE, EDIT, ADD, PATTERNS, VIEW, OPTIONS, TOOLS, HELP];
