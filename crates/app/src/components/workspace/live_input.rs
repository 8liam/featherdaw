//! Routes keyboard and MIDI notes through the same live-note commands, and
//! MIDI pitch bend to the channel that plays them.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Task};
use studio_core::audio::LaunchTarget;
use studio_core::{
    ChannelId, ChannelKind, ControlInput, EngineCommand, ExpressionKind, LinkSource, MIDI_DATA_MAX,
    TransportControl,
};
use studio_project::midi::ScoreLog;
use studio_state::actions::{StopPlayback, TogglePlay, ToggleRecord};
use studio_state::{AppState, learn_launch_key, press_launch_key};

use super::config::LINK_FEEDBACK_INTERVAL;
use super::types::Workspace;
use crate::audio::midi::{Backend, Event, Inputs, Message, Outputs};
use crate::audio::mpe::{Mpe, Reading};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Pedal(pub(super) u64, pub(super) u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Source {
    Typing(u8),
    Midi(Pedal, u8),
}

impl Source {
    fn key(self) -> u8 {
        match self {
            Self::Typing(key) | Self::Midi(_, key) => key,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LiveChannel {
    id: ChannelId,
    index: u32,
}

#[derive(Default)]
pub(super) struct LiveInput {
    held: HashMap<Source, LiveChannel>,
    /// Launch slots held by MIDI keys. They play no notes, and the sustain
    /// pedal does not hold them.
    launched: HashMap<Source, LaunchTarget>,
    pedal: HashSet<Pedal>,
    deferred: HashSet<Source>,
    /// The channel the wheel last moved off center, to recenter it when
    /// the selection moves elsewhere.
    bent: Option<LiveChannel>,
    /// The input port that bent it.
    bent_by: u64,
    midi: Option<Inputs>,
    /// Which channels carry one note each, and their expression.
    mpe: Mpe,
    /// Outputs of the connected devices, for controller feedback.
    outputs: Option<Outputs>,
    /// The input port each linked control was last heard on, so its
    /// feedback goes back to the same device.
    heard: HashMap<(LinkSource, u8, u8), u64>,
    _receive: Option<Task<()>>,
    _discover: Option<Task<()>>,
    _feedback: Option<Task<()>>,
    /// Hears the typing keyboard in third-party plugin windows.
    pub(super) _typed: Option<Task<()>>,
}

#[cfg(test)]
impl LiveInput {
    /// Whether no key is held and the wheel is centered.
    pub(super) fn is_idle(&self) -> bool {
        self.held.is_empty() && self.bent.is_none()
    }
}

impl Workspace {
    pub(super) fn start_midi(
        &mut self,
        backend: Rc<dyn Backend>,
        selected: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let (inputs, queue) = Inputs::new(backend.clone(), selected);
        self.live.midi = Some(inputs);
        self.live.outputs = Some(Outputs::new(backend));
        self.refresh_midi(cx);
        self.live._receive = Some(cx.spawn(async move |this, cx| {
            while let Ok(event) = queue.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if this.live.midi.as_ref().is_some_and(Inputs::overflowed) {
                        while queue.try_recv().is_ok() {}
                        this.release_live(|source| matches!(source, Source::Midi(..)), cx);
                        this.live.pedal.clear();
                    } else if this
                        .live
                        .midi
                        .as_ref()
                        .is_some_and(|midi| midi.connected(event.port))
                    {
                        this.midi_event(event, cx);
                    }
                });
            }
        }));
        self.live._discover = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |this, cx| this.refresh_midi(cx)).is_err() {
                    break;
                }
            }
        }));
        // Feedback runs on the UI thread at a fixed rate: automation never
        // sends more often than this, and the audio thread never sends.
        self.live._feedback = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LINK_FEEDBACK_INTERVAL).await;
                if this.update(cx, |this, cx| this.send_feedback(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// Sends controller feedback for linked values that moved, each to the
    /// device its control was last heard on, else to every device with an
    /// output.
    fn send_feedback(&mut self, cx: &mut Context<Self>) {
        let messages = studio_state::controller_feedback(Instant::now(), cx);
        let (Some(midi), Some(outputs)) = (&self.live.midi, &mut self.live.outputs) else {
            return;
        };
        for feedback in messages {
            let device = self
                .live
                .heard
                .iter()
                .find(|((source, number, channel), _)| {
                    feedback.link.hears(&ControlInput {
                        channel: *channel,
                        source: *source,
                        number: *number,
                        value: 0,
                    })
                })
                .and_then(|(_, token)| midi.name(*token));
            outputs.send(device, &feedback.message);
        }
    }

    pub(super) fn select_midi(&mut self, selected: Option<Vec<String>>, cx: &mut Context<Self>) {
        if let Some(midi) = &mut self.live.midi {
            midi.select(selected);
            self.refresh_midi(cx);
        }
    }

    fn refresh_midi(&mut self, cx: &mut Context<Self>) {
        let Some(midi) = &mut self.live.midi else {
            return;
        };
        let removed = midi.refresh();
        if let Some(outputs) = &mut self.live.outputs {
            outputs.refresh(&midi.names());
        }
        if !removed.is_empty() {
            self.live.mpe.forget(&removed);
            self.live.heard.retain(|_, token| !removed.contains(token));
            self.release_live(|source| matches!(source, Source::Midi(Pedal(port, _), _) if removed.contains(&port)), cx);
            self.live.pedal.retain(|pedal| !removed.contains(&pedal.0));
            // An unplugged wheel cannot be let go of.
            if removed.contains(&self.live.bent_by) {
                self.recenter(cx);
            }
        }
    }

    pub(super) fn midi_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let pedal = Pedal(event.port, event.channel);
        let received_at = Some(event.received_at);
        let settings = AppState::global(cx).project.read(cx).project().mpe;
        let reading = self
            .live
            .mpe
            .read(event.port, event.channel, event.message, settings);
        match reading {
            Reading::Plain => {}
            Reading::Setup => return,
            Reading::Note { kind, value } => {
                self.live_express(pedal, kind, value, received_at, cx);
                return;
            }
        }
        if self.link_event(&event, cx) {
            return;
        }
        // The channel whose pedal holds the notes of `channel`.
        let master = |live: &LiveInput, Pedal(port, channel)| {
            Pedal(port, live.mpe.master(port, channel, settings))
        };
        match event.message {
            Message::NoteOn { key, velocity } => {
                Self::log_score(|log| log.note_on(key, velocity, event.received_at), cx);
                let source = Source::Midi(pedal, key);
                if self.live.held.contains_key(&source) {
                    self.live_up_at(source, received_at, cx);
                }
                if learn_launch_key(key, cx) {
                    return;
                }
                if let Some(target) = press_launch_key(key, cx) {
                    self.live.launched.insert(source, target);
                    return;
                }
                self.live_down_at(source, velocity, received_at, cx);
                for (kind, value) in self.live.mpe.current(pedal.0, pedal.1, settings) {
                    self.express(source, kind, value, received_at, cx);
                }
            }
            Message::NoteOff(key) => {
                Self::log_score(|log| log.note_off(key, event.received_at), cx);
                let source = Source::Midi(pedal, key);
                self.release_launched(|held| held == source, cx);
                let sustained = self.live.pedal.contains(&pedal)
                    || self.live.pedal.contains(&master(&self.live, pedal));
                if sustained && self.live.held.contains_key(&source) {
                    self.live.deferred.insert(source);
                } else {
                    self.live_up_at(source, received_at, cx);
                }
            }
            Message::Sustain(true) => {
                self.live.pedal.insert(pedal);
            }
            Message::Sustain(false) => {
                self.live.pedal.remove(&pedal);
                let keys: Vec<_> = self
                    .live
                    .deferred
                    .iter()
                    .copied()
                    .filter(|source| {
                        matches!(source, Source::Midi(p, _)
                            if *p == pedal || master(&self.live, *p) == pedal)
                    })
                    .collect();
                for key in keys {
                    self.live_up_at(key, received_at, cx);
                }
            }
            Message::AllNotesOff => {
                self.live.pedal.remove(&pedal);
                self.release_launched(
                    |source| matches!(source, Source::Midi(p, _) if p == pedal),
                    cx,
                );
                let ended: Vec<_> = self
                    .live
                    .held
                    .keys()
                    .copied()
                    .filter(|source| {
                        matches!(source, Source::Midi(p, _)
                            if *p == pedal || master(&self.live, *p) == pedal)
                    })
                    .collect();
                for source in ended {
                    self.live_up_at(source, received_at, cx);
                }
            }
            Message::PitchBend { value, .. } => {
                self.live_bend(value, cx);
                self.live.bent_by = event.port;
            }
            // Links took the controller already, and pressure outside an MPE
            // zone plays nothing.
            Message::Controller { .. } | Message::Pressure(_) => {}
        }
    }

    /// Changes the expression of every held note on MPE member channel
    /// `member`.
    fn live_express(
        &mut self,
        member: Pedal,
        kind: ExpressionKind,
        value: f32,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        let sources: Vec<_> = self
            .live
            .held
            .keys()
            .copied()
            .filter(|source| matches!(source, Source::Midi(p, _) if *p == member))
            .collect();
        for source in sources {
            self.express(source, kind, value, received_at, cx);
        }
    }

    /// Plays and records one expression value of the held note `source`.
    fn express(
        &mut self,
        source: Source,
        kind: ExpressionKind,
        value: f32,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        let Some(&target) = self.live.held.get(&source) else {
            return;
        };
        self.record_expression(source, kind, value, received_at, cx);
        self.send(
            EngineCommand::NoteExpression {
                channel: target.index,
                key: source.key(),
                kind,
                value,
            },
            cx,
        );
    }

    /// Offers a MIDI message to the controller links and the "Link to
    /// controller" dialog. Returns true when they took it, so a linked key
    /// does not also play. Note offs always go on, so held notes end.
    fn link_event(&mut self, event: &Event, cx: &mut Context<Self>) -> bool {
        let (source, number, value) = match event.message {
            Message::Controller { cc, value } => (LinkSource::Cc, cc, u16::from(value)),
            Message::NoteOn { key, velocity } => (
                LinkSource::Note,
                key,
                // Velocity back to its 7-bit value; at least 1 so it is on.
                ((velocity * f32::from(MIDI_DATA_MAX)).round() as u16).max(1),
            ),
            Message::NoteOff(key) => (LinkSource::Note, key, 0),
            Message::PitchBend { raw, .. } => (LinkSource::PitchBend, 0, raw),
            Message::Sustain(_) | Message::AllNotesOff | Message::Pressure(_) => return false,
        };
        let input = ControlInput {
            channel: event.channel,
            source,
            number,
            value,
        };
        let outcome = studio_state::control_input(input, event.received_at, cx);
        if outcome.consumed {
            self.live
                .heard
                .insert((source, number, event.channel), event.port);
        }
        for control in outcome.transport {
            Self::press_transport(control, cx);
        }
        outcome.consumed && !matches!(event.message, Message::NoteOff(_))
    }

    /// Presses a transport button for a linked controller, as its keyboard
    /// shortcut would.
    fn press_transport(control: TransportControl, cx: &mut Context<Self>) {
        let action: Box<dyn gpui::Action> = match control {
            TransportControl::Play => Box::new(TogglePlay),
            TransportControl::Stop => Box::new(StopPlayback),
            TransportControl::Record => Box::new(ToggleRecord),
        };
        let Some(window) = cx
            .active_window()
            .or_else(|| cx.windows().into_iter().next())
        else {
            return;
        };
        let _ = window.update(cx, |_, window, cx| window.dispatch_action(action, cx));
    }

    /// Adds a played note to the score log behind "Dump score log".
    fn log_score(log: impl FnOnce(&mut ScoreLog), cx: &mut Context<Self>) {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, _| log(&mut state.score_log));
    }

    /// The first selected channel, unless it plays audio clips.
    fn live_target(cx: &mut Context<Self>) -> Option<LiveChannel> {
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let index = app
            .workspace
            .read(cx)
            .selected_channels
            .first()
            .and_then(|id| project.channel_index(*id))
            .filter(|&index| {
                !matches!(project.channels[index].kind, ChannelKind::AudioClip { .. })
            })?;
        Some(LiveChannel {
            id: project.channels[index].id,
            index: index as u32,
        })
    }

    /// Recenters the channel the wheel left bent.
    fn recenter(&mut self, cx: &mut Context<Self>) {
        let Some(bent) = self.live.bent.take() else {
            return;
        };
        let project = AppState::global(cx).project.read(cx).project();
        if let Some(index) = project.channel_index(bent.id) {
            self.send(
                EngineCommand::PitchBend {
                    channel: index as u32,
                    value: 0.0,
                },
                cx,
            );
        }
    }

    /// Bends the live channel. A channel left bent by an earlier selection
    /// is recentered first.
    fn live_bend(&mut self, value: f32, cx: &mut Context<Self>) {
        let target = Self::live_target(cx);
        if self.live.bent != target {
            self.recenter(cx);
        }
        let Some(target) = target else {
            return;
        };
        self.send(
            EngineCommand::PitchBend {
                channel: target.index,
                value,
            },
            cx,
        );
        self.live.bent = (value != 0.0).then_some(target);
    }

    pub(super) fn live_down(&mut self, source: Source, velocity: f32, cx: &mut Context<Self>) {
        self.live_down_at(source, velocity, None, cx);
    }

    fn live_down_at(
        &mut self,
        source: Source,
        velocity: f32,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        if self.live.held.contains_key(&source) {
            return;
        }
        let Some(target) = Self::live_target(cx) else {
            return;
        };
        let key = source.key();
        let already_sounding = self
            .live
            .held
            .iter()
            .any(|(other, &channel)| channel == target && other.key() == key);
        self.live.held.insert(source, target);
        self.record_note_on(source, target.id, key, velocity, received_at, cx);
        if !already_sounding {
            self.send(
                EngineCommand::NoteOn {
                    channel: target.index,
                    key,
                    velocity,
                },
                cx,
            );
        }
    }

    pub(super) fn live_up(&mut self, source: Source, cx: &mut Context<Self>) {
        self.live_up_at(source, None, cx);
    }

    fn live_up_at(&mut self, source: Source, received_at: Option<Instant>, cx: &mut Context<Self>) {
        self.live.deferred.remove(&source);
        let Some(target) = self.live.held.remove(&source) else {
            return;
        };
        self.record_note_off(source, received_at, cx);
        let key = source.key();
        if self
            .live
            .held
            .iter()
            .any(|(other, &channel)| channel == target && other.key() == key)
        {
            return;
        }
        self.send(
            EngineCommand::NoteOff {
                channel: target.index,
                key,
            },
            cx,
        );
    }

    /// Release moved/deleted channels against the old engine channel order.
    pub(super) fn release_moved_channels(&mut self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let moved: Vec<_> = self
            .live
            .held
            .iter()
            .filter_map(|(&source, target)| {
                (project.channel_index(target.id) != Some(target.index as usize)).then_some(source)
            })
            .collect();
        for source in moved {
            self.live_up(source, cx);
        }
    }

    pub(super) fn release_live(&mut self, filter: impl Fn(Source) -> bool, cx: &mut Context<Self>) {
        self.release_launched(&filter, cx);
        let keys: Vec<_> = self
            .live
            .held
            .keys()
            .copied()
            .filter(|key| filter(*key))
            .collect();
        for key in keys {
            self.live_up(key, cx);
        }
    }

    /// Lets go of launch slots, which ends gate slots.
    fn release_launched(&mut self, filter: impl Fn(Source) -> bool, cx: &mut Context<Self>) {
        let released = self.live.launched.extract_if(|source, _| filter(*source));
        let targets: Vec<_> = released.map(|(_, target)| target).collect();
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |bridge, _| {
            for target in targets {
                bridge.release_launch(target);
            }
        });
    }

    pub(super) fn release_all_live(&mut self, cx: &mut Context<Self>) {
        self.release_live(|_| true, cx);
        self.live.pedal.clear();
    }
}
