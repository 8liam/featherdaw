//! Whole-song tests on audio synthesized here (no fixture files).

use std::f32::consts::TAU;

use studio_compose::{Key, PitchClass, ScaleKind, parse_progression};

use super::{ChordQuality, Mode, SongAnalysis, analyze_song_samples};

const RATE: u32 = 44_100;
const BPM: f64 = 124.0;
const A: u8 = 9;
const F: u8 = 5;
const C: u8 = 0;
const G: u8 = 7;

/// Bar roots of i-VI-III-VII in A minor, with pad voicings and bass notes.
const LOOP: [(u8, ChordQuality, [u8; 3], u8); 4] = [
    (A, ChordQuality::Minor, [57, 60, 64], 45),
    (F, ChordQuality::Major, [57, 60, 65], 41),
    (C, ChordQuality::Major, [60, 64, 67], 48),
    (G, ChordQuality::Major, [55, 59, 62], 43),
];

struct Song {
    left: Vec<f32>,
    right: Vec<f32>,
    noise: u32,
}

impl Song {
    fn new(secs: f64) -> Song {
        let length = (secs * f64::from(RATE)) as usize;
        Song {
            left: vec![0.0; length],
            right: vec![0.0; length],
            noise: 0x9E37_79B9,
        }
    }

    fn add(&mut self, start: f64, samples: &[f32], pan: f32) {
        let offset = (start * f64::from(RATE)).round() as usize;
        let (gain_left, gain_right) = (1.0 - pan.max(0.0), 1.0 + pan.min(0.0));
        for (index, value) in samples.iter().enumerate() {
            if let Some(slot) = self.left.get_mut(offset + index) {
                *slot += value * gain_left;
            }
            if let Some(slot) = self.right.get_mut(offset + index) {
                *slot += value * gain_right;
            }
        }
    }

    fn noise(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn midi_hz(note: u8) -> f32 {
    440.0 * 2_f32.powf((f32::from(note) - 69.0) / 12.0)
}

/// Sine with a little second harmonic, short attack and release.
fn tone(hz: f32, secs: f64, amplitude: f32, attack: f32) -> Vec<f32> {
    let length = (secs * f64::from(RATE)) as usize;
    let release = 0.03 * RATE as f32;
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let rise = (t / attack).min(1.0);
            let fall = ((length - i) as f32 / release).min(1.0);
            let wave = (TAU * hz * t).sin() + 0.25 * (2.0 * TAU * hz * t).sin();
            amplitude * rise * fall * wave
        })
        .collect()
}

fn kick() -> Vec<f32> {
    let length = (0.25 * RATE as f32) as usize;
    let mut phase = 0.0_f32;
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            phase += TAU * (45.0 + 65.0 * (-t / 0.03).exp()) / RATE as f32;
            0.9 * (-t / 0.08).exp() * phase.sin()
        })
        .collect()
}

fn snare(song: &mut Song) -> Vec<f32> {
    let length = (0.18 * RATE as f32) as usize;
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            0.5 * (-t / 0.05).exp() * song.noise()
                + 0.15 * (-t / 0.04).exp() * (TAU * 190.0 * t).sin()
        })
        .collect()
}

/// High-passed noise click.
fn hat(song: &mut Song) -> Vec<f32> {
    let length = (0.05 * RATE as f32) as usize;
    let mut last = 0.0;
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let now = song.noise();
            let high = now - last;
            last = now;
            0.25 * (-t / 0.012).exp() * high
        })
        .collect()
}

struct Arrangement {
    intro_bars: usize,
    drum_bars: usize,
    /// Hats on every sixteenth with off-beat ones delayed by this share of a
    /// sixteenth; `None` puts closed hats on the off-beat eighths.
    swung_sixteenths: Option<f64>,
}

fn render(arrangement: &Arrangement) -> Song {
    let beat = 60.0 / BPM;
    let bar = 4.0 * beat;
    let sixteenth = beat / 4.0;
    let bars = arrangement.intro_bars + arrangement.drum_bars;
    let mut song = Song::new(bars as f64 * bar + 1.0);
    for index in 0..bars {
        let start = index as f64 * bar;
        let (_, _, voicing, bass) = LOOP[index % LOOP.len()];
        for (voice, note) in voicing.iter().enumerate() {
            let pan = [-0.5, 0.0, 0.5][voice];
            song.add(start, &tone(midi_hz(*note), bar, 0.12, 0.03), pan);
        }
        if index < arrangement.intro_bars {
            continue;
        }
        for beat_index in 0..4 {
            let at = start + beat_index as f64 * beat;
            song.add(at, &kick(), 0.0);
            song.add(at, &tone(midi_hz(bass), beat * 0.9, 0.35, 0.005), 0.0);
            if beat_index % 2 == 1 {
                let hit = snare(&mut song);
                song.add(at, &hit, 0.0);
            }
        }
        match arrangement.swung_sixteenths {
            None => {
                for eighth in 0..4 {
                    let hit = hat(&mut song);
                    song.add(start + eighth as f64 * beat + 2.0 * sixteenth, &hit, 0.2);
                }
            }
            Some(delay) => {
                for step in 0..16 {
                    let late = if step % 2 == 1 {
                        delay * sixteenth
                    } else {
                        0.0
                    };
                    let hit = hat(&mut song);
                    song.add(start + step as f64 * sixteenth + late, &hit, 0.2);
                }
            }
        }
    }
    song
}

fn analyze(song: &Song) -> SongAnalysis {
    analyze_song_samples(&song.left, &song.right, RATE).unwrap()
}

fn chord_at_bar(analysis: &SongAnalysis, bar: u32) -> Option<(u8, ChordQuality)> {
    let beat = bar * 4;
    analysis
        .chords
        .iter()
        .find(|c| (c.start_beat..c.start_beat + c.beats).contains(&beat))
        .map(|c| (c.root, c.quality))
}

#[test]
fn four_on_the_floor_song_in_a_minor() {
    let song = render(&Arrangement {
        intro_bars: 8,
        drum_bars: 16,
        swung_sixteenths: None,
    });
    let analysis = analyze(&song);
    let report = serde_json::to_string(&analysis).unwrap();

    assert!(
        (analysis.tempo.bpm - BPM as f32).abs() <= 1.0,
        "tempo {}",
        analysis.tempo.bpm
    );
    assert!(
        analysis.grid.first_downbeat_secs.abs() < 0.05,
        "downbeat {}",
        analysis.grid.first_downbeat_secs
    );
    let key = analysis.key.unwrap();
    assert_eq!((key.tonic, key.mode), (A, Mode::Minor), "{report}");

    let drums = &analysis.drums;
    for step in 0..16 {
        let kick = drums.kick[step];
        if step % 4 == 0 {
            assert!(kick > 0.6, "kick step {step}: {kick} {:?}", drums.kick);
        } else {
            assert!(kick < 0.2, "kick step {step}: {kick} {:?}", drums.kick);
        }
    }
    assert!(
        drums.snare[4] > 0.6 && drums.snare[12] > 0.6,
        "snare {:?}",
        drums.snare
    );
    for step in [0, 2, 6, 8, 10, 14] {
        assert!(
            drums.snare[step] < 0.3,
            "snare step {step} {:?}",
            drums.snare
        );
    }
    assert!(drums.swing < 0.15, "swing {}", drums.swing);

    assert!(
        analysis
            .sections
            .iter()
            .any(|s| s.start_bar.abs_diff(8) <= 1),
        "sections {:?}",
        analysis
            .sections
            .iter()
            .map(|s| s.start_bar)
            .collect::<Vec<_>>()
    );

    let bars = analysis.bars.len() as u32;
    let correct = (0..bars)
        .filter(|bar| {
            let (root, quality, ..) = LOOP[*bar as usize % LOOP.len()];
            chord_at_bar(&analysis, *bar) == Some((root, quality))
        })
        .count();
    assert!(
        correct * 4 >= bars as usize * 3,
        "chords right on {correct} of {bars}"
    );

    let progression = analysis.progression.as_ref().unwrap();
    let rotations = [
        "i-VI-III-VII",
        "VI-III-VII-i",
        "III-VII-i-VI",
        "VII-i-VI-III",
    ];
    assert!(
        rotations.contains(&progression.numerals.as_str()),
        "{}",
        progression.numerals
    );
    let a_minor = Key {
        root: PitchClass::new(A),
        scale: ScaleKind::Minor,
    };
    assert_eq!(
        parse_progression(&progression.numerals, a_minor)
            .unwrap()
            .len(),
        4
    );

    let drum_start = 8 * 4;
    let notes = &analysis.bass.notes;
    let drum_beats: Vec<usize> = (drum_start..notes.len()).collect();
    let matched = drum_beats
        .iter()
        .filter(|beat| {
            let root = LOOP[(*beat / 4) % LOOP.len()].0;
            notes[**beat].is_some_and(|note| note % 12 == root)
        })
        .count();
    assert!(
        matched * 4 >= drum_beats.len() * 3,
        "bass right on {matched} of {}",
        drum_beats.len()
    );
    assert!(
        notes
            .iter()
            .take(drum_start)
            .filter(|n| n.is_some())
            .count()
            <= 4,
        "{notes:?}"
    );
    println!(
        "tempo {:.2}, downbeat {:.3} s, chords {correct}/{bars}, bass {matched}/{}, sections {:?}, kick {:?}, snare {:?}",
        analysis.tempo.bpm,
        analysis.grid.first_downbeat_secs,
        drum_beats.len(),
        analysis
            .sections
            .iter()
            .map(|s| (s.start_bar, s.role, s.group.as_str()))
            .collect::<Vec<_>>(),
        drums.kick,
        drums.snare,
    );
}

#[test]
fn swung_sixteenth_hats_read_as_swing() {
    // Off-beat sixteenths land 0.2 of a sixteenth late: swing 0.6 on the
    // contract's scale, where a third of a sixteenth is full triplet feel.
    let song = render(&Arrangement {
        intro_bars: 0,
        drum_bars: 12,
        swung_sixteenths: Some(0.2),
    });
    let analysis = analyze(&song);
    assert!(
        (analysis.tempo.bpm - BPM as f32).abs() <= 1.0,
        "tempo {}",
        analysis.tempo.bpm
    );
    let swing = analysis.drums.swing;
    assert!(swing > 0.3 && swing < 0.9, "swing {swing}");
    // Hats right after a snare hit read weaker: the snare's noise tail masks them.
    assert!(
        analysis.drums.hats.iter().all(|h| *h > 0.4),
        "hats {:?}",
        analysis.drums.hats
    );
    println!("swing {swing:.2}, tempo {:.2}", analysis.tempo.bpm);
}

#[test]
fn silence_and_short_input_return_warnings() {
    let silence = vec![0.0_f32; RATE as usize * 3];
    let analysis = analyze_song_samples(&silence, &silence, RATE).unwrap();
    assert!(analysis.key.is_none());
    assert!(analysis.bars.is_empty());
    assert!(!analysis.warnings.is_empty());
    let json = serde_json::to_string(&analysis).unwrap();
    let back: SongAnalysis = serde_json::from_str(&json).unwrap();
    assert_eq!(back.bars.len(), 0);

    let blip = tone(220.0, 0.3, 0.5, 0.01);
    let short = analyze_song_samples(&blip, &blip, RATE).unwrap();
    assert!(serde_json::to_string(&short).is_ok());
    assert!(short.stereo_width.abs() < 1e-6);
}

#[test]
#[ignore = "timing run: cargo test --release -p studio-analysis -- --ignored --nocapture"]
fn four_minute_song_timing() {
    let bars = (240.0 / (4.0 * 60.0 / BPM)) as usize;
    let song = render(&Arrangement {
        intro_bars: 8,
        drum_bars: bars - 8,
        swung_sixteenths: None,
    });
    let started = std::time::Instant::now();
    let analysis = analyze(&song);
    println!(
        "{:.1} s of audio analyzed in {:.2} s ({} sections, {} chords)",
        analysis.duration_secs,
        started.elapsed().as_secs_f64(),
        analysis.sections.len(),
        analysis.chords.len()
    );
}

#[test]
fn white_noise_has_flat_tilt_and_full_width() {
    let mut song = Song::new(4.0);
    let left: Vec<f32> = (0..song.left.len()).map(|_| 0.3 * song.noise()).collect();
    let right: Vec<f32> = (0..song.right.len()).map(|_| 0.3 * song.noise()).collect();
    let analysis = analyze_song_samples(&left, &right, RATE).unwrap();
    assert!(
        analysis.tilt_db_per_octave.abs() < 0.5,
        "tilt {}",
        analysis.tilt_db_per_octave
    );
    assert!(
        (analysis.stereo_width - 1.0).abs() < 0.1,
        "width {}",
        analysis.stereo_width
    );
}
