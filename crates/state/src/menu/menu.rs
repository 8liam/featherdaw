//! Turns the menu spec into actions and check states.

use gpui::{Action, App};
use studio_core::{PlayMode, Snap};

use super::types::{MenuCommand, Toggle, ToggleState};
use crate::actions;
use crate::app_state::AppState;
use crate::workspace_state::WorkspaceState;

impl MenuCommand {
    /// The action the item dispatches.
    pub fn action(self) -> Box<dyn Action> {
        match self {
            Self::NewFromTemplate(template) => Box::new(actions::NewFromTemplate { template }),
            Self::NewFromUserTemplate => Box::new(actions::NewFromUserTemplate),
            Self::SaveAsTemplate => Box::new(actions::SaveAsTemplate),
            Self::Open => Box::new(actions::Open),
            Self::OpenPackage => Box::new(actions::OpenPackage),
            Self::Save => Box::new(actions::Save),
            Self::SaveAs => Box::new(actions::SaveAs),
            Self::SaveNewVersion => Box::new(actions::SaveNewVersion),
            Self::ExportWav => Box::new(actions::ExportWav),
            Self::ExportWav24 => Box::new(actions::ExportWav24),
            Self::ExportMidi => Box::new(actions::ExportMidi),
            Self::ExportPackage => Box::new(actions::ExportPackage),
            Self::ImportMidi => Box::new(actions::ImportMidi),
            Self::ImportMidiPianoRoll => Box::new(actions::ImportMidiPianoRoll),
            Self::DumpScoreLog => Box::new(actions::DumpScoreLog),
            Self::LinkLastTweaked => Box::new(actions::LinkLastTweaked),
            Self::ControllerLinks => Box::new(actions::ControllerLinks),
            Self::OpenRecent(index) => Box::new(actions::OpenRecent { index }),
            Self::ClearRecent => Box::new(actions::ClearRecent),
            Self::Undo => Box::new(actions::Undo),
            Self::UndoStep => Box::new(actions::UndoStep),
            Self::Redo => Box::new(actions::Redo),
            Self::AddChannel => Box::new(actions::AddChannel),
            Self::AddPlaylistTrack => Box::new(actions::AddPlaylistTrack),
            Self::ManagePlugins => Box::new(actions::ShowPlugins),
            Self::PluginPicker => Box::new(actions::ShowPluginPicker),
            Self::NextEmptyPattern => Box::new(actions::NextEmptyPattern),
            Self::NextEmptyPatternNamed => Box::new(actions::NextEmptyPatternNamed),
            Self::FirstEmptyPattern => Box::new(actions::FirstEmptyPattern),
            Self::InsertPattern => Box::new(actions::InsertPattern),
            Self::DeletePattern => Box::new(actions::DeletePattern),
            Self::MovePatternUp => Box::new(actions::MovePatternUp),
            Self::MovePatternDown => Box::new(actions::MovePatternDown),
            Self::RenamePattern => Box::new(actions::RenamePattern),
            Self::ClonePattern => Box::new(actions::ClonePattern),
            Self::NextPattern => Box::new(actions::NextPattern),
            Self::PrevPattern => Box::new(actions::PrevPattern),
            Self::Playlist => Box::new(actions::TogglePlaylist),
            Self::PianoRoll => Box::new(actions::TogglePianoRoll),
            Self::ChannelRack => Box::new(actions::ToggleChannelRack),
            Self::Mixer => Box::new(actions::ToggleMixer),
            Self::Browser => Box::new(actions::ToggleBrowser),
            Self::Performance => Box::new(actions::TogglePerformance),
            Self::Maximize => Box::new(actions::MaximizePlaylist),
            Self::CloseAll => Box::new(actions::CloseAllPanels),
            Self::Minimize => Box::new(actions::Minimize),
            Self::DebugOverlay => Box::new(actions::ToggleDebugOverlay),
            Self::Settings(tab) => Box::new(actions::OpenSettings { tab }),
            Self::TypingPiano => Box::new(actions::ToggleTypingPiano),
            Self::Metronome => Box::new(actions::ToggleMetronome),
            Self::CountIn => Box::new(actions::ToggleCountIn),
            Self::PlayStop => Box::new(actions::TogglePlay),
            Self::SongMode => Box::new(actions::ToggleSongMode),
            Self::Snap => Box::new(actions::ToggleSnap),
            Self::Panic => Box::new(actions::Panic),
            Self::RestartAudio => Box::new(actions::RestartAudio),
            Self::CommandPalette => Box::new(actions::OpenCommandPalette),
            Self::Help => Box::new(actions::OpenHelp),
            Self::Demo => Box::new(actions::OpenDemo),
        }
    }
}

impl ToggleState {
    /// The switches of a workspace.
    pub fn of(workspace: &WorkspaceState) -> Self {
        Self {
            typing_piano: workspace.typing_piano,
            metronome: workspace.metronome,
            count_in: workspace.count_in,
            song_mode: workspace.play_mode == PlayMode::Song,
            snap: workspace.snap != Snap::None,
        }
    }

    /// The switches of the running app. All off before the app state exists.
    pub fn read(cx: &App) -> Self {
        cx.try_global::<AppState>()
            .map(|app| Self::of(app.workspace.read(cx)))
            .unwrap_or_default()
    }

    /// Whether one switch is on.
    pub fn is_on(self, toggle: Toggle) -> bool {
        match toggle {
            Toggle::TypingPiano => self.typing_piano,
            Toggle::Metronome => self.metronome,
            Toggle::CountIn => self.count_in,
            Toggle::SongMode => self.song_mode,
            Toggle::Snap => self.snap,
        }
    }
}
