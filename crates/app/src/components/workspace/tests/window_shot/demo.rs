//! The song in the picture: sixteen bright tracks in four bar blocks, with
//! audio, automation and markers, so every kind of clip shows.

use std::path::PathBuf;

use studio_core::{
    Automation, AutomationPoint, AutomationTarget, Bpm, Channel, ChannelAutomation, ChannelId,
    ChannelKind, Clip, ClipSource, CurveShape, MixerTrackIndex, Note, PanelKind, Pattern,
    PatternLane, PatternLength, PlaylistTrackId, Project, Rgb, SampleRef, Tick, TimeMarker,
};
use studio_plugin::builtin::PRISM_ID;
use studio_plugin::{ProcessorConfig, ProcessorId};

const NAME: &str = "Window shot";
const TEMPO: f64 = 124.0;
const BAR: u64 = 384;
const STEP: u64 = 24;
const STEPS_PER_BAR: u32 = 16;
/// Bars of one block of the arrangement, and of every pattern.
const BLOCK: u64 = 4;
const DRUM_KEY: u8 = 60;
const VELOCITIES: [f32; 5] = [0.86, 0.62, 0.7, 0.66, 0.8];

/// (step, key, steps) of one note.
type Hit = (u32, u8, u32);

/// What a pattern plays.
enum Part {
    /// The drum key on these steps of every bar.
    Steps(&'static [u32]),
    /// Notes that repeat every so many bars.
    Notes(u32, &'static [Hit]),
}

/// A sampler with one pattern, on a playlist track of the same name.
struct Track {
    name: &'static str,
    color: u32,
    /// Pack sample, or none for a synth.
    sample: Option<&'static str>,
    part: Part,
    /// Blocks its clip is placed in.
    blocks: &'static [u64],
}

const EIGHTHS: &[u32] = &[0, 2, 4, 6, 8, 10, 12, 14];
const SIXTEENTHS: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

const TRACKS: [Track; 12] = [
    Track {
        name: "Kick",
        color: 0xeabc43,
        sample: Some("Drums/Kicks/Kick - Hard.wav"),
        part: Part::Steps(&[0, 4, 8, 12]),
        blocks: &[1, 2, 3, 5, 6, 7, 8, 11, 12, 13, 14],
    },
    Track {
        name: "Clap",
        color: 0xe88a2e,
        sample: Some("Drums/Claps/Clap - Room.wav"),
        part: Part::Steps(&[4, 12]),
        blocks: &[2, 3, 5, 6, 7, 8, 11, 12, 13],
    },
    Track {
        name: "Hats",
        color: 0xd9c85c,
        sample: Some("Drums/Hats/Hat - Closed Tight.wav"),
        part: Part::Steps(EIGHTHS),
        blocks: &[0, 1, 2, 3, 5, 6, 7, 8, 9, 11, 12, 13, 14],
    },
    Track {
        name: "Open Hat",
        color: 0xc8b04a,
        sample: Some("Drums/Hats/Hat - Open.wav"),
        part: Part::Steps(&[2, 6, 10, 14]),
        blocks: &[3, 5, 6, 7, 8, 11, 12, 13],
    },
    Track {
        name: "Perc",
        color: 0xd86f3c,
        sample: Some("Drums/Percussion/Conga - Skin.wav"),
        part: Part::Steps(&[3, 6, 11, 14]),
        blocks: &[1, 2, 3, 6, 7, 8, 12, 13],
    },
    Track {
        name: "Clap Roll",
        color: 0xde6e3e,
        sample: Some("Drums/Claps/Clap - Tight.wav"),
        part: Part::Steps(SIXTEENTHS),
        blocks: &[4, 10],
    },
    Track {
        name: "Bass",
        color: 0xd94f4f,
        sample: Some("Drums/808/808 - Round [C1].wav"),
        part: Part::Notes(
            2,
            &[
                (0, 33, 6),
                (6, 45, 2),
                (10, 33, 4),
                (16, 36, 6),
                (22, 48, 2),
                (26, 31, 4),
                (30, 43, 2),
            ],
        ),
        blocks: &[2, 3, 5, 6, 7, 8, 11, 12, 13],
    },
    Track {
        name: "Chords",
        color: 0x9b6bd9,
        sample: None,
        part: Part::Notes(
            4,
            &[
                (0, 57, 15),
                (0, 60, 15),
                (0, 64, 15),
                (16, 53, 15),
                (16, 57, 15),
                (16, 60, 15),
                (32, 55, 15),
                (32, 60, 15),
                (32, 64, 15),
                (48, 55, 15),
                (48, 59, 15),
                (48, 62, 15),
            ],
        ),
        blocks: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
    },
    Track {
        name: "Lead",
        color: 0x3dc4c8,
        sample: None,
        part: Part::Notes(
            2,
            &[
                (0, 76, 3),
                (4, 79, 2),
                (6, 81, 2),
                (10, 84, 4),
                (16, 79, 3),
                (20, 76, 2),
                (24, 74, 4),
                (30, 72, 2),
            ],
        ),
        blocks: &[5, 6, 7, 8, 11, 12, 13],
    },
    Track {
        name: "Arp",
        color: 0x4b8fe0,
        sample: None,
        part: Part::Notes(
            1,
            &[
                (0, 69, 1),
                (2, 72, 1),
                (4, 76, 1),
                (6, 81, 1),
                (8, 76, 1),
                (10, 72, 1),
                (12, 76, 1),
                (14, 81, 1),
            ],
        ),
        blocks: &[4, 7, 8, 10, 13],
    },
    Track {
        name: "Pad",
        color: 0xd96fb0,
        sample: None,
        part: Part::Notes(4, &[(0, 57, 32), (0, 64, 32), (32, 55, 32), (32, 62, 32)]),
        blocks: &[8, 9, 10],
    },
    Track {
        name: "Piano",
        color: 0xeac25f,
        sample: None,
        part: Part::Notes(
            2,
            &[
                (0, 57, 15),
                (0, 60, 15),
                (0, 64, 15),
                (0, 76, 6),
                (6, 74, 2),
                (8, 72, 4),
                (12, 74, 3),
                (16, 57, 15),
                (16, 60, 15),
                (16, 64, 15),
                (16, 76, 7),
                (28, 76, 3),
                (24, 77, 3),
            ],
        ),
        blocks: &[9],
    },
];

/// Audio clips as (track, color, pack sample, bars, first bars).
const AUDIO: [(&str, u32, &str, u64, &[u64]); 2] = [
    (
        "Vocal",
        0x3fa85a,
        "Loops/Break - 140 BPM.wav",
        2,
        &[20, 24, 28, 32],
    ),
    ("Riser", 0x7f8fa0, "FX/Riser - Air.wav", 4, &[16, 40]),
];

/// Envelopes as (track, color, points as (bar, value), first bars).
type Envelope = (&'static str, u32, &'static [(u64, f32)], &'static [u64]);
const ENVELOPES: [Envelope; 2] = [
    (
        "Chords Cutoff",
        0x9b6bd9,
        &[(0, 0.2), (2, 0.25), (3, 0.85), (4, 0.9)],
        &[4, 16],
    ),
    (
        "Pad Volume",
        0xd96fb0,
        &[(0, 0.2), (2, 0.2), (3, 0.75), (5, 0.75), (6, 0.2), (8, 0.2)],
        &[36],
    ),
];

const MARKERS: [(&str, u64); 7] = [
    ("Intro", 0),
    ("Verse", 8),
    ("Build", 16),
    ("Drop", 20),
    ("Break", 36),
    ("Drop 2", 44),
    ("Outro", 60),
];

struct Song {
    project: Project,
    /// Playlist track the next part goes on.
    row: usize,
}

impl Song {
    fn track(&mut self, name: &str, color: u32) -> PlaylistTrackId {
        let track = &mut self.project.playlist.tracks[self.row];
        self.row += 1;
        track.name = name.to_owned();
        track.color = Rgb(color);
        track.id
    }

    /// Adds a channel, with a mixer track of its own.
    fn channel(
        &mut self,
        name: &str,
        color: u32,
        sample: Option<&str>,
        kind: impl FnOnce(Option<studio_core::SampleId>) -> ChannelKind,
    ) -> ChannelId {
        let sample = sample.map(|path| {
            let id = self.project.allocate_sample_id();
            self.project.samples.push(SampleRef {
                id,
                path: PathBuf::from(format!("pack:/{path}")),
                relative_path: None,
            });
            id
        });
        let id = self.project.allocate_channel_id();
        let mut channel = Channel::sampler(id, name);
        channel.kind = kind(sample);
        channel.color = Rgb(color);
        let insert = self.row;
        channel.mixer_track = MixerTrackIndex(insert as u16);
        self.project.channels.push(channel);
        self.project.mixer.tracks[insert].name = name.to_owned();
        self.project.mixer.tracks[insert].color = Rgb(color);
        id
    }

    fn place(&mut self, track: PlaylistTrackId, bar: u64, bars: u64, source: ClipSource) {
        let id = self.project.allocate_clip_id();
        self.project.playlist.clips.push(Clip {
            id,
            track,
            start: Tick(bar * BAR),
            length: Tick(bars * BAR),
            source,
            muted: false,
        });
    }

    fn part(&mut self, part: &Track) {
        let track = self.track(part.name, part.color);
        let channel = self.channel(part.name, part.color, part.sample, |sample| match sample {
            Some(sample) => ChannelKind::Sampler {
                sample: Some(sample),
                root_key: DRUM_KEY,
            },
            None => ChannelKind::Instrument {
                processor: ProcessorConfig::new(ProcessorId::new(PRISM_ID)),
            },
        });
        let bars = BLOCK as u32;
        let hits: Vec<Hit> = match part.part {
            Part::Steps(steps) => (0..bars)
                .flat_map(|bar| {
                    steps
                        .iter()
                        .map(move |step| (bar * STEPS_PER_BAR + step, DRUM_KEY, 1))
                })
                .collect(),
            Part::Notes(every, notes) => (0..bars / every)
                .flat_map(|turn| {
                    notes.iter().map(move |&(step, key, length)| {
                        (turn * every * STEPS_PER_BAR + step, key, length)
                    })
                })
                .collect(),
        };
        let mut notes: Vec<Note> = hits
            .into_iter()
            .enumerate()
            .map(|(index, (step, key, length))| Note {
                id: self.project.allocate_note_id(),
                start: Tick(u64::from(step) * STEP),
                length: Tick(u64::from(length) * STEP),
                key,
                velocity: VELOCITIES[index % VELOCITIES.len()],
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            })
            .collect();
        notes.sort_by_key(|note| (note.start, note.id));
        let id = self.project.allocate_pattern_id();
        let mut pattern = Pattern::numbered(id, 1);
        pattern.name = part.name.to_owned();
        pattern.color = Rgb(part.color);
        pattern.length = PatternLength::Steps(bars * STEPS_PER_BAR);
        pattern.lanes.push(PatternLane { channel, notes });
        self.project.patterns.push(pattern);
        for block in part.blocks {
            let source = ClipSource::Pattern {
                pattern: id,
                offset: Tick::ZERO,
            };
            self.place(track, block * BLOCK, BLOCK, source);
        }
    }

    fn envelope(&mut self, (name, color, points, bars): Envelope) {
        let track = self.track(name, color);
        let id = self.project.allocate_automation_id();
        let target = AutomationTarget::Channel {
            channel: self.project.channels[self.row % TRACKS.len()].id,
            param: ChannelAutomation::Volume,
        };
        let mut automation = Automation::flat(id, name, target, 0.0, Tick::ZERO);
        automation.color = Rgb(color);
        automation.points = points
            .iter()
            .map(|&(bar, value)| AutomationPoint {
                time: Tick(bar * BAR),
                value,
                shape: CurveShape::Single,
                tension: 0.0,
            })
            .collect();
        self.project.automation.push(automation);
        let length = points.last().map_or(0, |point| point.0);
        for &bar in bars {
            let source = ClipSource::Automation {
                automation: id,
                offset: Tick::ZERO,
            };
            self.place(track, bar, length, source);
        }
    }
}

/// The song, with the piano roll's pattern last and panels placed at
/// `panels` as (kind, [x, y, width, height]) inside the desk.
pub(super) fn project(panels: &[(PanelKind, [f32; 4])], shown: &[PanelKind]) -> Project {
    let mut song = Song {
        project: Project::new_default(),
        row: 0,
    };
    song.project.meta.name = NAME.to_owned();
    song.project.tempo = Bpm(TEMPO);
    song.project.channels.clear();
    song.project.patterns.clear();
    for part in &TRACKS {
        song.part(part);
    }
    for (name, color, sample, bars, starts) in AUDIO {
        let track = song.track(name, color);
        let channel = song.channel(name, color, Some(sample), |sample| ChannelKind::AudioClip {
            sample: sample.unwrap(),
        });
        for &bar in starts {
            let source = ClipSource::Audio {
                channel,
                offset_frames: 0,
                audio: Default::default(),
            };
            song.place(track, bar, bars, source);
        }
    }
    for envelope in ENVELOPES {
        song.envelope(envelope);
    }
    for (name, bar) in MARKERS {
        let id = song.project.allocate_marker_id();
        song.project.playlist.markers.push(TimeMarker {
            id,
            at: Tick(bar * BAR),
            name: name.to_owned(),
            action: Default::default(),
            signature: None,
        });
    }
    song.project
        .playlist
        .clips
        .sort_by_key(|clip| (clip.start, clip.id));
    for panel in &mut song.project.panels.panels {
        panel.visible = shown.contains(&panel.kind);
        if let Some((_, [x, y, width, height])) =
            panels.iter().find(|(kind, _)| *kind == panel.kind)
        {
            (panel.x, panel.y) = (*x, *y);
            (panel.width, panel.height) = (*width, *height);
        }
    }
    song.project
}
