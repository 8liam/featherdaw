//! Workspace construction, store subscriptions and rendering.

use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::component::notification::Notification;
use gpui::component::resizable::ResizableState;
use gpui::{
    AppContext as _, Context, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div,
};
use studio_core::{PanelKind, PlayMode};
use studio_editors::{AudioEditor, PianoRoll, PitchEditor, Playlist};
use studio_panels::{Browser, ChannelRack, Mixer, Performance, Toolbar};
use studio_state::{AppState, EngineEvent, ProjectEvent, WorkspaceEvent};
use studio_ui::theme;

use super::config::*;
use super::types::{Launch, PanelId, Pending, Workspace};
use crate::audio;
use crate::components::debug_overlay::DebugOverlay;

/// Identifies the audio notification, so a new one replaces it.
pub(super) struct AudioNotice;

impl Workspace {
    /// Builds the child views, follows the stores and applies the launch options.
    pub(crate) fn new(launch: Launch, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let visible = launch.settings.panels.clone();
        let workspace_state = AppState::global(cx).workspace.clone();
        workspace_state.update(cx, |state, cx| {
            for kind in [
                PanelKind::Playlist,
                PanelKind::ChannelRack,
                PanelKind::PianoRoll,
                PanelKind::Mixer,
                PanelKind::Browser,
                PanelKind::AudioEditor,
                PanelKind::Performance,
                PanelKind::PitchEditor,
            ] {
                state.set_panel_visible(kind, visible.contains(&kind), cx);
            }
            state.set_hint(FIRST_HINT, cx);
            state
                .global_links
                .clone_from(&launch.settings.controller_links);
        });
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            toolbar: cx.new(|cx| Toolbar::new(window, cx)),
            browser: cx.new(|cx| Browser::new(window, cx)),
            playlist: cx.new(|cx| Playlist::new(window, cx)),
            channel_rack: cx.new(|cx| ChannelRack::new(window, cx)),
            piano_roll: cx.new(|cx| PianoRoll::new(window, cx)),
            mixer: cx.new(|cx| Mixer::new(window, cx)),
            audio_editor: cx.new(|cx| AudioEditor::new(window, cx)),
            performance: cx.new(|cx| Performance::new(window, cx)),
            pitch_editor: cx.new(PitchEditor::new),
            floating: Vec::new(),
            space: cx.new(|_| Default::default()),
            playlist_frame: cx.focus_handle(),
            stack: FLOATING.map(PanelId::from).to_vec(),
            plugins: Vec::new(),
            plugin_places: Default::default(),
            desk_size: Default::default(),
            restore: None,
            split: cx.new(|_| ResizableState::default()),
            browser_width: launch.settings.browser_width,
            live: Default::default(),
            take: None,
            editor_input: None,
            monitor: None,
            devices: Default::default(),
            exporting: false,
            overlay: DebugOverlay::new(launch.started),
            transient: None,
            _subscriptions: Vec::new(),
        };
        this.build_floating(window, cx);
        this.follow(window, cx);
        if audio::initialized(cx) {
            this.start_midi(
                launch.midi.clone(),
                launch.settings.audio.midi_inputs.clone(),
                cx,
            );
            this.watch_devices(window, cx);
        }
        this.focus_first(window, cx);
        this.apply_launch(launch, window, cx);
        // The starter kit loaded before the window existed.
        this.update_title(window, cx);
        this
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let workspace = app.workspace.clone();
        let engine = app.engine.clone();
        self._subscriptions.extend([
            cx.subscribe_in(&project, window, |this, _, event, window, cx| {
                this.project_changed(*event, window, cx);
            }),
            cx.subscribe(&self.audio_editor, |this, _, event, cx| {
                this.audio_editor_event(*event, cx);
            }),
            cx.observe_in(&workspace, window, |this, state, window, cx| {
                crate::menus::refresh_toggles(cx);
                let typing = state.read(cx).typing_piano;
                super::typing::share_piano_keys(typing);
                if !typing {
                    this.release_notes(cx);
                }
                let state = state.read(cx);
                if this
                    .take
                    .as_ref()
                    .is_some_and(|take| !take.matches(state.current_pattern, state.play_mode))
                {
                    this.finish_take(window, cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(
                &workspace,
                window,
                |this, _, event, window, cx| match event {
                    WorkspaceEvent::PanelShown(kind) => this.set_panel(*kind, true, window, cx),
                    WorkspaceEvent::PanelHidden(kind) => this.set_panel(*kind, false, window, cx),
                    // The piano roll scrolls itself.
                    WorkspaceEvent::RevealPianoRoll { .. } => {}
                    WorkspaceEvent::OpenChannelSettings(channel) => {
                        studio_panels::channel_rack::open_channel_settings(*channel, window, cx)
                    }
                    WorkspaceEvent::OpenPluginEditor(key, title) => {
                        this.open_plugin(*key, title.clone(), window, cx);
                    }
                },
            ),
            cx.subscribe_in(&engine, window, |this, _, event, window, cx| match event {
                EngineEvent::TransportChanged => this.sync_take(cx),
                EngineEvent::DeviceFault(fault) => this.audio_fault(*fault, window, cx),
                EngineEvent::DeviceRerouted => this.audio_rerouted(cx),
                _ => {}
            }),
            // Key ups go to the focused view: once focus leaves the workspace
            // (a dialog, a popup) a typed key's release never reaches it.
            cx.on_focus_out(&self.focus_handle, window, |this, _, _, cx| {
                this.release_notes(cx);
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.release_notes(cx);
                }
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                studio_ui::follow_appearance(window.appearance(), cx);
            }),
            // A closed or removed view must not leave the keymap without a target.
            cx.on_focus_lost(window, Self::recover_focus),
        ]);
        self.intercept_typing(window, cx);
        self.guard_close(window, cx);
    }

    fn project_changed(
        &mut self,
        event: ProjectEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, ProjectEvent::Loaded | ProjectEvent::Changed(_)) {
            self.sync_monitor(cx);
        }
        match event {
            ProjectEvent::Loaded => {
                self.take = None;
                self.release_all_live(cx);
                self.send(studio_core::EngineCommand::Panic, cx);
                self.send(studio_core::EngineCommand::Stop, cx);
                self.restore = None;
                self.close_plugins(window, cx);
                self.plugin_places.clear();
                self.apply_layout(cx);
                self.focus_first(window, cx);
                self.refresh_recent(cx);
            }
            ProjectEvent::Changed(studio_state::ChangeScope::All) => {
                self.release_moved_channels(cx);
                self.apply_layout(cx);
            }
            ProjectEvent::Changed(studio_state::ChangeScope::Channels) => {
                self.release_moved_channels(cx)
            }
            ProjectEvent::Changed(_) => {}
            ProjectEvent::Saved => self.refresh_recent(cx),
        }
        if matches!(event, ProjectEvent::Changed(_)) {
            self.follow_plugins(window, cx);
        }
        self.update_title(window, cx);
    }

    fn apply_launch(&mut self, mut launch: Launch, window: &mut Window, cx: &mut Context<Self>) {
        if launch.options.debug_overlay {
            self.overlay.set_shown(true, cx);
        }
        if let Some(error) = launch.audio_error {
            let message = format!("{NO_AUDIO}: {error}");
            // The notification layer exists once the window's root does.
            cx.defer_in(window, |this, window, cx| {
                this.audio_notice(message, window, cx);
            });
        }
        if !launch.settings.star_prompt_shown {
            self.schedule_star_prompt(window, cx);
        }
        let recovery = launch.autosave.take().and_then(|mut autosave| {
            self.schedule_autosave(autosave.directory, autosave.interval, window, cx);
            autosave.recovery.take()
        });
        let mode = launch.options.song.then_some(PlayMode::Song);
        let play = launch.options.play;
        if let Some(backup) = recovery {
            cx.defer_in(window, move |this, window, cx| {
                this.offer_recovery(backup, launch.options.project, play, mode, window, cx);
            });
            return;
        }
        match launch.options.project {
            Some(path) => {
                cx.defer_in(window, move |this, window, cx| {
                    this.open_then(path, play, mode, window, cx);
                });
            }
            None => self.start_playing(play, mode, cx),
        }
    }

    pub(super) fn audio_notice(
        &mut self,
        message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = cx.weak_entity();
        let notice = Notification::error(message)
            .id::<AudioNotice>()
            .action(move |_, _, _| {
                let workspace = workspace.clone();
                Button::new("restart-audio")
                    .label(RESTART_AUDIO)
                    .on_click(move |_, window, cx| {
                        let _ = workspace.update(cx, |this, cx| this.restart_audio(window, cx));
                    })
            });
        window.push_notification(notice, cx);
    }

    /// Focuses the channel rack when it is open, else the playlist.
    pub(super) fn focus_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rack = AppState::global(cx).workspace.read(cx).panels.channel_rack;
        let handle = if rack {
            self.channel_rack.focus_handle(cx)
        } else {
            self.playlist.focus_handle(cx)
        };
        window.focus(&handle, cx);
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.overlay.begin_frame();
        let colors = theme(cx).colors;
        let root = div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            // The mouse works on panels, so their keys come back with it.
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                if studio_ui::control_focused(window) {
                    this.leave_control(window, cx);
                }
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .text_color(colors.text)
            .on_key_up(cx.listener(Self::key_up))
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .child(self.toolbar.clone())
            .child(self.main_area(cx))
            .children(self.overlay.element(cx))
            .child(self.overlay.probe());
        self.listen(root, cx)
    }
}

impl Pending {
    /// Runs the step. Unsaved changes have been dealt with.
    pub(super) fn run(
        self,
        this: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        match self {
            Pending::OpenPicked => this.pick_project(window, cx),
            Pending::OpenPackagePicked => this.pick_package(window, cx),
            Pending::NewFromTemplate(template) => this.new_from_template(template, window, cx),
            Pending::NewFromUserTemplate => this.pick_user_template(window, cx),
            Pending::Open(path) => this.open_then(path, false, None, window, cx),
            Pending::OpenDemo(path) => this.open_project_copy(path, window, cx),
            Pending::Quit => this.quit(cx),
        }
    }
}
