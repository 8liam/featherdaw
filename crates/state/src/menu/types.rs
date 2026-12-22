//! Menu spec types.

use studio_project::BuiltinTemplate;

use crate::types::SettingsTab;

/// Everything a main menu item can do. The native menu bar and the toolbar
/// menu both turn it into an action with [`MenuCommand::action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    NewFromTemplate(BuiltinTemplate),
    NewFromUserTemplate,
    SaveAsTemplate,
    Open,
    OpenPackage,
    Save,
    SaveAs,
    SaveNewVersion,
    ExportWav,
    ExportWav24,
    ExportMidi,
    ExportPackage,
    ImportMidi,
    ImportMidiPianoRoll,
    DumpScoreLog,
    LinkLastTweaked,
    ControllerLinks,
    OpenRecent(usize),
    ClearRecent,
    Undo,
    UndoStep,
    Redo,
    AddChannel,
    AddPlaylistTrack,
    ManagePlugins,
    PluginPicker,
    NextEmptyPattern,
    NextEmptyPatternNamed,
    FirstEmptyPattern,
    RenamePattern,
    ClonePattern,
    InsertPattern,
    DeletePattern,
    MovePatternUp,
    MovePatternDown,
    NextPattern,
    PrevPattern,
    Playlist,
    PianoRoll,
    ChannelRack,
    Mixer,
    Browser,
    Performance,
    Maximize,
    CloseAll,
    Minimize,
    DebugOverlay,
    Settings(SettingsTab),
    TypingPiano,
    Metronome,
    CountIn,
    PlayStop,
    SongMode,
    Snap,
    Panic,
    RestartAudio,
    CommandPalette,
    Help,
    Demo,
}

/// A switch whose item shows a check mark while it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    TypingPiano,
    Metronome,
    CountIn,
    SongMode,
    Snap,
}

/// One clickable item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItemSpec {
    /// Shown text. Dialog openers end in ASCII "...".
    pub label: &'static str,
    pub command: MenuCommand,
    /// Key text for items whose key has no Cmd. A native menu cannot show
    /// those keys itself, so it appends this to the label.
    pub key: Option<&'static str>,
    /// The switch the item flips, if any.
    pub toggle: Option<Toggle>,
}

/// One row of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    Item(MenuItemSpec),
    Separator,
    Submenu(MenuSpec),
    /// The recent projects submenu. Its items come from the settings file.
    RecentProjects(&'static str),
}

/// A menu and its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuSpec {
    pub label: &'static str,
    pub entries: &'static [MenuEntry],
}

/// Which switches are on, for check marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToggleState {
    pub typing_piano: bool,
    pub metronome: bool,
    pub count_in: bool,
    pub song_mode: bool,
    pub snap: bool,
}
