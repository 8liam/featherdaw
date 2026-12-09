//! Routes keyboard and MIDI notes through the same live-note commands.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use gpui::{Context, Task};
use studio_core::{ChannelId, ChannelKind, EngineCommand};
use studio_state::AppState;

use super::types::Workspace;
use crate::audio::midi::{Event, Inputs, Message};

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
    pedal: HashSet<Pedal>,
    deferred: HashSet<Source>,
    midi: Option<Inputs>,
    _receive: Option<Task<()>>,
    _discover: Option<Task<()>>,
}

impl Workspace {
    pub(super) fn start_midi(&mut self, selected: Option<Vec<String>>, cx: &mut Context<Self>) {
        let (inputs, queue) = Inputs::new(selected);
        self.live.midi = Some(inputs);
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
        if !removed.is_empty() {
            self.release_live(|source| matches!(source, Source::Midi(Pedal(port, _), _) if removed.contains(&port)), cx);
            self.live.pedal.retain(|pedal| !removed.contains(&pedal.0));
        }
    }

    fn midi_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let pedal = Pedal(event.port, event.channel);
        let received_at = Some(event.received_at);
        match event.message {
            Message::NoteOn { key, velocity } => {
                let source = Source::Midi(pedal, key);
                if self.live.held.contains_key(&source) {
                    self.live_up_at(source, received_at, cx);
                }
                self.live_down_at(source, velocity, received_at, cx);
            }
            Message::NoteOff(key) => {
                let source = Source::Midi(pedal, key);
                if self.live.pedal.contains(&pedal) && self.live.held.contains_key(&source) {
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
                    .filter(|source| matches!(source, Source::Midi(p, _) if *p == pedal))
                    .collect();
                for key in keys {
                    self.live_up_at(key, received_at, cx);
                }
            }
            Message::AllNotesOff => {
                self.live.pedal.remove(&pedal);
                self.release_live_at(
                    |source| matches!(source, Source::Midi(p, _) if p == pedal),
                    received_at,
                    cx,
                );
            }
        }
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
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let Some(channel) = app
            .workspace
            .read(cx)
            .selected_channels
            .first()
            .and_then(|id| project.channel_index(*id))
            .filter(|&index| {
                !matches!(project.channels[index].kind, ChannelKind::AudioClip { .. })
            })
        else {
            return;
        };
        let target = LiveChannel {
            id: project.channels[channel].id,
            index: channel as u32,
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
                    channel: channel as u32,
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
        self.release_live_at(filter, None, cx);
    }

    fn release_live_at(
        &mut self,
        filter: impl Fn(Source) -> bool,
        received_at: Option<Instant>,
        cx: &mut Context<Self>,
    ) {
        let keys: Vec<_> = self
            .live
            .held
            .keys()
            .copied()
            .filter(|key| filter(*key))
            .collect();
        for key in keys {
            self.live_up_at(key, received_at, cx);
        }
    }

    pub(super) fn release_all_live(&mut self, cx: &mut Context<Self>) {
        self.release_live(|_| true, cx);
        self.live.pedal.clear();
    }
}
