//! Global actions. The app handles them; toolbar and menus dispatch them.

use std::path::PathBuf;

use gpui::{Action, App};

use crate::types::SettingsTab;

gpui::actions!(
    studio,
    [
        TogglePlay,
        PlayPause,
        StopPlayback,
        ToggleRecord,
        ToggleCountIn,
        ToggleSongMode,
        ToggleMetronome,
        Panic,
        ToggleTypingPiano,
        Undo,
        UndoStep,
        Redo,
        Open,
        OpenPackage,
        NewFromUserTemplate,
        SaveAsTemplate,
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
        AddChannel,
        AddPlaylistTrack,
        RestartAudio,
        ToggleSnap,
        NextPattern,
        PrevPattern,
        NextEmptyPattern,
        ClonePattern,
        RenamePattern,
        NextEmptyPatternNamed,
        FirstEmptyPattern,
        InsertPattern,
        DeletePattern,
        MovePatternUp,
        MovePatternDown,
        TogglePlaylist,
        ToggleChannelRack,
        TogglePianoRoll,
        ToggleMixer,
        ToggleBrowser,
        TogglePerformance,
        MaximizePlaylist,
        CloseFocusedPanel,
        CloseAllPanels,
        CyclePanels,
        OpenHelp,
        OpenDemo,
        ShowPlugins,
        ShowPluginPicker,
        OpenCommandPalette,
        ToggleDebugOverlay,
        ClearRecent,
        Minimize,
    ]
);

/// Opens the settings window on one tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct OpenSettings {
    /// The tab shown first.
    pub tab: SettingsTab,
}

/// Replaces the project with a new one from a built-in template, asking
/// about unsaved changes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct NewFromTemplate {
    /// The template.
    pub template: studio_project::BuiltinTemplate,
}

/// Opens an entry of the recent files list.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct OpenRecent {
    /// Position in the list, starting at zero.
    pub index: usize,
}

/// Opens a project file, asking about unsaved changes first as File > Open
/// does.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct OpenPath {
    /// The `.osp` file.
    pub path: PathBuf,
}

/// Imports a MIDI file into new channels and a new pattern, as File >
/// Import > MIDI file does after its dialog.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct ImportMidiPath {
    /// The `.mid` file.
    pub path: PathBuf,
}

/// Asks the app to import `path` through [`ImportMidiPath`], once the
/// window is free.
pub fn request_import_midi(path: PathBuf, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&ImportMidiPath { path }));
}

/// Asks the app to open `path` through [`OpenPath`]. Safe to call from a
/// window's own event handler: the action goes out once the window is free.
pub fn request_open(path: PathBuf, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&OpenPath { path }));
}

/// Renders playlist clips to one audio file and swaps them for an audio
/// clip, as FL Studio's consolidate does.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct ConsolidateClips {
    /// Pattern or audio clips.
    pub clips: Vec<studio_core::ClipId>,
}

/// Opens the options to turn an audio clip into notes.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct ConvertToMidi {
    /// Audio clip to read.
    pub clip: studio_core::ClipId,
}

/// Part of the song a menu can turn into audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleSource {
    /// One channel through its mixer route.
    Channel(studio_core::ChannelId),
    /// One mixer track, not the master.
    MixerTrack(studio_core::MixerTrackIndex),
}

/// Renders a channel or a mixer track to an audio clip over the loop region,
/// or over the whole song without one.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct ResampleToAudio {
    /// What to render.
    pub source: ResampleSource,
    /// Take the source's own notes and clips out of that stretch.
    pub replace: bool,
}

/// Asks the app to resample `source` through [`ResampleToAudio`]. Safe to
/// call from a window's own event handler.
pub fn request_resample(source: ResampleSource, replace: bool, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&ResampleToAudio { source, replace }));
}

/// Asks the app to consolidate `clips` through [`ConsolidateClips`]. Safe
/// to call from a window's own event handler.
pub fn request_consolidate(clips: Vec<studio_core::ClipId>, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&ConsolidateClips { clips }));
}

/// Asks the app to convert `clip` through [`ConvertToMidi`]. Safe to call
/// from a window's own event handler.
pub fn request_convert_to_midi(clip: studio_core::ClipId, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&ConvertToMidi { clip }));
}
