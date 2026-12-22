//! A generated song shared by the integration tests and the benchmark.

use std::sync::Arc;

use studio_core::{
    Bpm, ClipFades, FadeCurve, PPQ, RenderChannel, RenderClip, RenderClipAudio, RenderClipKind,
    RenderMixerTrack, RenderNote, RenderPattern, RenderSong, SampleBuffer, Tick,
};

const INSERTS: u16 = 16;
const BAR: u64 = PPQ as u64 * 4;

/// A short stereo tone.
pub fn sample(frames: usize) -> Arc<SampleBuffer> {
    let wave = |frame: usize| ((frame % 100) as f32 / 100.0 - 0.5) * 0.1;
    Arc::new(SampleBuffer {
        sample_rate: 44_100,
        channels: 2,
        frames,
        data: (0..frames).chain(0..frames).map(wave).collect(),
    })
}

/// `channels` channels over 16 inserts, two patterns, a four bar playlist with
/// overlapping pattern clips and one audio clip. `seed` varies the notes.
pub fn song(channels: u32, seed: u64) -> RenderSong {
    let pattern = |shift: u64| RenderPattern {
        length: Tick(BAR),
        notes: {
            let mut notes: Vec<RenderNote> = (0..channels)
                .flat_map(|channel| {
                    (0..4).map(move |beat| RenderNote {
                        start: Tick(
                            beat * u64::from(PPQ)
                                + (u64::from(channel) * 3 + shift) % u64::from(PPQ),
                        ),
                        length: Tick(24 + u64::from(channel)),
                        channel,
                        key: 48 + (channel % 24) as u8,
                        velocity: 0.8,
                        release: studio_core::DEFAULT_NOTE_RELEASE,
                        pan: 0.0,
                        glide: Default::default(),
                        fine_pitch: 0.0,
                        curve: None,
                    })
                })
                .collect();
            notes.sort_by_key(|note| note.start);
            notes
        },
    };
    let clip = |bar: u64, pattern: u32| RenderClip {
        start: Tick(bar * BAR),
        end: Tick((bar + 1) * BAR + 48),
        kind: RenderClipKind::Pattern {
            pattern,
            offset: Tick::ZERO,
        },
    };
    let mut clips: Vec<RenderClip> = (0..4).map(|bar| clip(bar, (bar % 2) as u32)).collect();
    clips.push(RenderClip {
        start: Tick(BAR / 2),
        end: Tick(BAR * 3),
        kind: RenderClipKind::Audio {
            channel: 0,
            offset_frames: 100,
            audio: RenderClipAudio {
                buffer: Some(0),
                fades: ClipFades {
                    fade_in: Tick(BAR / 4),
                    fade_out: Tick(BAR / 2),
                    fade_in_curve: FadeCurve::EqualPower,
                    fade_out_curve: FadeCurve::SCurve,
                },
                buffer_ppm: 1_500_000,
                speed_ppm: 1_189_207,
                gain_millibels: -300,
                reverse: false,
            },
        },
    });
    clips.sort_by_key(|clip| clip.start);
    RenderSong {
        tempo: Bpm(128.0),
        time_signature: studio_core::TimeSignature::default(),
        channels: (0..channels)
            .map(|index| RenderChannel {
                sample: Some(sample(20_000)),
                root_key: 60,
                volume: 0.8,
                pan: 0.0,
                muted: false,
                pitch: 0.0,
                mixer_track: (index % u32::from(INSERTS)) as u16 + 1,
                instrument: None,
                voice: Default::default(),
                children: Vec::new(),
            })
            .collect(),
        patterns: vec![pattern(seed % 24), pattern(12)],
        clips,
        mixer: (0..=INSERTS)
            .map(|_| RenderMixerTrack {
                volume: 0.9,
                pan: 0.0,
                muted: false,
                solo: false,
                route_to: 0,
                effects: Default::default(),
                sends: [None; studio_core::MAX_MIXER_SENDS],
                stereo: studio_core::RenderStereo::NEUTRAL,
            })
            .collect(),
        song_length: Tick(BAR * 4 + 48),
        loop_region: None,
        markers: Vec::new(),
        automation: Vec::new(),
        tempo_map: Default::default(),
        // A stretched, pitched copy with fades, as clip settings make.
        clip_buffers: vec![sample(30_000)],
        controllers: Vec::new(),
        performance: Default::default(),
        curves: Vec::new(),
    }
}
