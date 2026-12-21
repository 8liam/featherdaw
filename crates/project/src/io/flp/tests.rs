use std::path::Path;

use studio_core::{ChannelKind, ClipSource, Glide, MixerTrackIndex, PPQ, Tick};

use super::config::*;
use super::{FlpError, FlpImport, import_flp, import_flp_bytes, is_flp_file};

/// Builds FL Studio project bytes event by event.
#[derive(Default)]
struct Writer {
    events: Vec<u8>,
    unicode: bool,
}

impl Writer {
    fn fl9() -> Self {
        let mut writer = Self::default();
        writer.ascii(FL_VERSION, "9.0.0");
        writer
    }

    fn fl20() -> Self {
        let mut writer = Self {
            unicode: true,
            ..Self::default()
        };
        writer.ascii(FL_VERSION, "20.8.4.2576");
        writer
    }

    fn byte(&mut self, id: u8, value: u8) -> &mut Self {
        self.events.extend([id, value]);
        self
    }

    fn word(&mut self, id: u8, value: u16) -> &mut Self {
        self.events.push(id);
        self.events.extend(value.to_le_bytes());
        self
    }

    fn dword(&mut self, id: u8, value: u32) -> &mut Self {
        self.events.push(id);
        self.events.extend(value.to_le_bytes());
        self
    }

    fn data(&mut self, id: u8, payload: &[u8]) -> &mut Self {
        self.events.push(id);
        let mut length = payload.len();
        loop {
            let low = u8::try_from(length & 0x7f).unwrap();
            length >>= 7;
            if length == 0 {
                self.events.push(low);
                break;
            }
            self.events.push(low | 0x80);
        }
        self.events.extend(payload);
        self
    }

    fn ascii(&mut self, id: u8, text: &str) -> &mut Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        self.data(id, &bytes)
    }

    fn text(&mut self, id: u8, text: &str) -> &mut Self {
        if !self.unicode {
            return self.ascii(id, text);
        }
        let mut bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.extend([0, 0]);
        self.data(id, &bytes)
    }

    fn finish(&self, ppq: u16) -> Vec<u8> {
        let mut file = HEADER_ID.to_vec();
        file.extend(6u32.to_le_bytes());
        file.extend(0i16.to_le_bytes());
        file.extend(0u16.to_le_bytes());
        file.extend(ppq.to_le_bytes());
        file.extend(DATA_ID);
        file.extend(u32::try_from(self.events.len()).unwrap().to_le_bytes());
        file.extend(&self.events);
        file
    }
}

/// One 24-byte note.
fn note(position: u32, channel: u16, length: u32, key: u16, velocity: u8, pan: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(position.to_le_bytes());
    bytes.extend(0x4000u16.to_le_bytes());
    bytes.extend(channel.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend(key.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([NOTE_FINE_PITCH_CENTRE, 0, 64, 0, pan, velocity, 128, 128]);
    bytes
}

/// One 32-byte playlist item.
fn item(position: u32, base: u16, index: u16, length: u32, rvidx: u16, flags: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(position.to_le_bytes());
    bytes.extend(base.to_le_bytes());
    bytes.extend(index.to_le_bytes());
    bytes.extend(length.to_le_bytes());
    bytes.extend(rvidx.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend([120, 0]);
    bytes.extend(flags.to_le_bytes());
    bytes.extend([64, 100, 128, 128]);
    bytes.extend((-1.0f32).to_le_bytes());
    bytes.extend((-1.0f32).to_le_bytes());
    bytes
}

/// Channel levels: pan then volume.
fn levels(pan: i32, volume: u32) -> Vec<u8> {
    let mut bytes = pan.to_le_bytes().to_vec();
    bytes.extend(volume.to_le_bytes());
    bytes.extend([0; 16]);
    bytes
}

fn param(id: u8, insert: u16, slot: u16, value: i32) -> Vec<u8> {
    let mut bytes = vec![0; 4];
    bytes.extend([id, 0]);
    bytes.extend(((insert << PARAM_INSERT_SHIFT) | slot).to_le_bytes());
    bytes.extend(value.to_le_bytes());
    bytes
}

fn import(bytes: &[u8], folder: &Path) -> FlpImport {
    import_flp_bytes(bytes, folder, "song").expect("import")
}

/// An FL 9 song: two channels, a note pattern, a step pattern, pattern
/// blocks in the playlist and a mixer with effects.
fn fl9_song() -> Writer {
    let mut w = Writer::fl9();
    w.word(TEMPO_COARSE, 140)
        .word(TEMPO_FINE, 500)
        .byte(TIME_SIGNATURE_NUMERATOR, 3)
        .byte(TIME_SIGNATURE_BEAT, 4)
        .text(PROJECT_TITLE, "Night")
        .text(PROJECT_GENRE, "Jerk")
        .text(PROJECT_ARTISTS, "Someone");
    let mut notes = note(96, 1, 48, 64, 128, 0);
    notes.extend(note(0, 1, 24, 200, 64, 64));
    w.word(PATTERN_NEW, 1).data(PATTERN_NOTES, &notes);
    // Channel 0: a sampler with steps 0 and 4 in pattern 2.
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, TYPE_SAMPLER)
        .byte(CHANNEL_ENABLED, 1)
        .byte(CHANNEL_ROUTED_TO, 2)
        .data(CHANNEL_LEVELS, &levels(12_800, 5_000))
        .text(
            SAMPLE_PATH,
            "%FLStudioFactoryData%\\Data\\Patches\\Kick.wav",
        )
        .text(CHANNEL_NAME_OLD, "Kick")
        .dword(PLUGIN_COLOR, 0x0000_00ff)
        .word(PATTERN_NEW, 2)
        .word(STEP_DOT, 256)
        .word(STEP_DOT, 260)
        .word(PATTERN_NEW, 2)
        .text(PATTERN_NAME, "Drums");
    // Channel 1: 3x Osc, muted.
    w.word(CHANNEL_NEW, 1)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "3x Osc")
        .byte(CHANNEL_ENABLED, 0)
        .text(CHANNEL_NAME_OLD, "Lead");
    // Channel 2: a generator FeatherDAW lacks.
    w.word(CHANNEL_NEW, 2)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "Harmor")
        .text(CHANNEL_NAME_OLD, "Pad");
    let mut items = item(0, 0, 0x6000, 384, BLOCK_ROW_BASE - 1, 0x40);
    items.extend(item(
        384,
        0,
        0x6000,
        384,
        BLOCK_ROW_BASE - 2,
        0x40 | ITEM_FLAG_MUTED,
    ));
    w.data(PLAYLIST_ITEMS, &items);
    // Master: reverb in slot 0, an unknown effect in slot 1.
    w.dword(INSERT_COLOR, 0x0010_2030)
        .text(PLUGIN_INTERNAL_NAME, "Fruity Reeverb")
        .data(PLUGIN_WRAPPER, &[0, 0, 0, 0, 0, 0, 0, 0])
        .text(PLUGIN_INTERNAL_NAME, "Fruity Notebook")
        .data(PLUGIN_WRAPPER, &[0, 0, 0, 0, 1, 0, 0, 0])
        .dword(INSERT_OUTPUT, 0);
    // Insert 1: to master only.
    let mut to_master = vec![0u8; 4];
    to_master[0] = 1;
    w.text(INSERT_NAME, "Drums bus")
        .data(INSERT_ROUTING, &to_master)
        .dword(INSERT_OUTPUT, u32::MAX);
    // Insert 2: to insert 1 and master.
    let mut two_ways = vec![0u8; 4];
    two_ways[0] = 1;
    two_ways[1] = 1;
    w.text(INSERT_NAME, "Kick")
        .text(PLUGIN_INTERNAL_NAME, "Fruity Limiter")
        .data(PLUGIN_WRAPPER, &[2, 0, 0, 0, 0, 0, 0, 0])
        .data(INSERT_ROUTING, &two_ways)
        .dword(INSERT_OUTPUT, u32::MAX);
    let mut params = param(PARAM_VOLUME, 2, 0, 6_400);
    params.extend(param(PARAM_PAN, 2, 0, -3_200));
    params.extend(param(PARAM_SLOT_MIX, 0, 0, 6_400));
    params.extend(param(PARAM_SLOT_ENABLED, 0, 1, 0));
    params.extend(param(PARAM_ROUTE_FIRST + 1, 2, 0, 3_200));
    w.data(MIXER_PARAMS, &params);
    w
}

#[test]
fn recognizes_flp_paths() {
    assert!(is_flp_file(Path::new("/a/Song.FLP")));
    assert!(!is_flp_file(Path::new("/a/song.osp")));
}

#[test]
fn rejects_files_that_are_not_flp() {
    let folder = Path::new(".");
    assert_eq!(
        import_flp_bytes(b"MThd", folder, "x").unwrap_err(),
        FlpError::NotFlp
    );
    assert_eq!(
        import_flp_bytes(b"FLhd\x06\x00\x00\x00\x00", folder, "x").unwrap_err(),
        FlpError::TruncatedHeader
    );
    let mut header = Writer::default().finish(96);
    header.truncate(14);
    assert_eq!(
        import_flp_bytes(&header, folder, "x").unwrap_err(),
        FlpError::NoData
    );
}

#[test]
fn reads_song_settings() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    let project = &imported.project;
    assert!((project.tempo.0 - 140.5).abs() < 1e-9);
    assert_eq!(project.time_signature.numerator, 3);
    assert_eq!(project.meta.name, "Night");
    assert_eq!(project.meta.info.genre, "Jerk");
    assert_eq!(project.meta.author, "Someone");
}

#[test]
fn maps_channels_and_plugins() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Kick.wav"), b"RIFF").unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    let channels = &imported.project.channels;
    let names: Vec<_> = channels
        .iter()
        .map(|channel| channel.name.as_str())
        .collect();
    assert_eq!(names, ["Kick", "Lead", "Pad"]);

    let kick = &channels[0];
    let sample = match kick.kind {
        ChannelKind::Sampler { sample, .. } => sample,
        _ => None,
    }
    .expect("a sampler with a sample");
    let path = &imported
        .project
        .samples
        .iter()
        .find(|candidate| candidate.id == sample)
        .unwrap()
        .path;
    assert_eq!(path, &dir.path().join("Kick.wav"));
    assert!(imported.missing_samples.is_empty());
    assert!((kick.volume - 0.5).abs() < 1e-6);
    assert!((kick.pan - 1.0).abs() < 1e-6);
    assert_eq!(kick.mixer_track, MixerTrackIndex(2));
    assert_eq!(kick.color.0, 0x00ff_0000);

    let lead = &channels[1];
    assert!(lead.muted);
    assert_eq!(
        lead.processor().unwrap().processor.as_str(),
        studio_plugin::builtin::TRIOSC_ID
    );
    let pad = channels[2].processor().unwrap();
    assert_eq!(pad.processor.as_str(), "flp:Harmor");
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("Harmor has no FeatherDAW match")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn reads_notes_and_steps() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    let project = &imported.project;
    let lead = project.channels[1].id;
    let kick = project.channels[0].id;

    let verse = &project.patterns[0];
    assert_eq!(verse.name, "Pattern 1");
    let lane = verse
        .lanes
        .iter()
        .find(|lane| lane.channel == lead)
        .unwrap();
    assert_eq!(lane.notes.len(), 2);
    let first = lane.notes[0];
    assert_eq!(first.start, Tick(0));
    assert_eq!(first.key, 127, "key 200 is clamped");
    let second = lane.notes[1];
    assert_eq!(second.start, Tick(u64::from(PPQ)));
    assert_eq!(second.length, Tick(u64::from(PPQ) / 2));
    assert_eq!(second.key, 64);
    assert!((second.velocity - 1.0).abs() < 1e-6);
    assert!((second.pan + 1.0).abs() < 1e-6);
    assert_eq!(second.expr.glide, Glide::Off);
    assert!((second.expr.mod_x - 0.5).abs() < 1e-6);

    let drums = &project.patterns[1];
    assert_eq!(drums.name, "Drums");
    let steps = &drums
        .lanes
        .iter()
        .find(|lane| lane.channel == kick)
        .unwrap()
        .notes;
    let starts: Vec<_> = steps.iter().map(|note| note.start).collect();
    let step = u64::from(PPQ / studio_core::STEPS_PER_BEAT);
    assert_eq!(starts, [Tick(0), Tick(4 * step)]);
    assert_eq!(steps[0].length, Tick(step));
}

#[test]
fn scales_ticks_from_other_ppq() {
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0)
        .word(PATTERN_NEW, 1)
        .data(PATTERN_NOTES, &note(384, 0, 192, 60, 100, 64));
    let imported = import(&w.finish(192), Path::new("."));
    let note = imported.project.patterns[0].lanes[0].notes[0];
    assert_eq!(note.start, Tick(2 * u64::from(PPQ)));
    assert_eq!(note.length, Tick(u64::from(PPQ)));
}

#[test]
fn turns_pattern_blocks_into_tracks() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    let playlist = &imported.project.playlist;
    assert_eq!(playlist.tracks[0].name, "Pattern 1");
    assert_eq!(playlist.tracks[1].name, "Drums");
    assert_eq!(playlist.tracks.len(), studio_core::DEFAULT_PLAYLIST_TRACKS);
    assert_eq!(playlist.clips.len(), 2);
    let first = playlist.clips[0];
    assert_eq!(first.track, playlist.tracks[0].id);
    assert_eq!(first.length, Tick(384));
    assert!(matches!(
        first.source,
        ClipSource::Pattern { pattern, .. } if pattern == imported.project.patterns[0].id
    ));
    let second = playlist.clips[1];
    assert_eq!(second.start, Tick(384));
    assert_eq!(second.track, playlist.tracks[1].id);
    assert!(second.muted);
}

#[test]
fn reads_tracks_and_audio_clips_from_newer_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Vox.wav"), b"RIFF").unwrap();
    let mut w = Writer::fl20();
    w.dword(TEMPO, 92_500)
        .word(PATTERN_NEW, 1)
        .text(PATTERN_NAME, "Hook ♪")
        .data(PATTERN_NOTES, &note(0, 0, 96, 60, 100, 64));
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "Sytrus")
        .text(PLUGIN_NAME, "Keys");
    w.word(CHANNEL_NEW, 1)
        .byte(CHANNEL_TYPE, 4)
        .text(SAMPLE_PATH, "C:\\Users\\me\\Vox.wav")
        .text(PLUGIN_NAME, "Vox");
    let base = 20_480;
    let mut items = item(0, base, base + 1, 384, WIDE_PLAYLIST_LAST, 0);
    items.extend(item(768, base, 1, 192, WIDE_PLAYLIST_LAST - 2, 0));
    w.data(PLAYLIST_ITEMS, &items)
        .data(TRACK_DATA, &[0; 4])
        .text(TRACK_NAME, "Melody")
        .data(TRACK_DATA, &[0; 4])
        .data(TRACK_DATA, &[0; 4])
        .text(TRACK_NAME, "Vocals");
    let imported = import(&w.finish(96), dir.path());
    let project = &imported.project;
    assert!((project.tempo.0 - 92.5).abs() < 1e-9);
    assert_eq!(project.patterns[0].name, "Hook ♪");
    assert_eq!(project.channels[0].name, "Keys");
    assert_eq!(
        project.channels[0].processor().unwrap().processor.as_str(),
        studio_plugin::builtin::HEXFM_ID
    );
    let vox = &project.channels[1];
    assert!(
        matches!(vox.kind, ChannelKind::AudioClip { .. }),
        "{:?}",
        vox.kind
    );
    assert!(
        imported.missing_samples.is_empty(),
        "{:?}",
        imported.warnings
    );
    let tracks = &project.playlist.tracks;
    assert_eq!(tracks[0].name, "Melody");
    assert_eq!(tracks[2].name, "Vocals");
    let audio = project.playlist.clips[1];
    assert_eq!(audio.track, tracks[2].id);
    assert!(matches!(audio.source, ClipSource::Audio { channel, .. } if channel == vox.id));
}

#[test]
fn reads_the_mixer() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    let tracks = &imported.project.mixer.tracks;
    assert_eq!(tracks.len(), studio_core::MAX_MIXER_TRACKS);
    assert_eq!(tracks[0].name, "Master");
    assert_eq!(tracks[0].color.0, 0x0030_2010);
    let master = &tracks[0].effects;
    assert_eq!(master.len(), 2);
    assert_eq!(
        master[0].processor.processor.as_str(),
        studio_plugin::builtin::REVERB_ID
    );
    assert!((master[0].mix - 0.5).abs() < 1e-6);
    assert!(master[0].enabled);
    assert_eq!(master[1].name.as_deref(), Some("Fruity Notebook"));
    assert!(!master[1].enabled);

    assert_eq!(tracks[1].name, "Drums bus");
    assert_eq!(tracks[1].route_to, MixerTrackIndex::MASTER);
    let kick = &tracks[2];
    assert_eq!(kick.name, "Kick");
    assert_eq!(kick.route_to, MixerTrackIndex::MASTER);
    assert_eq!(kick.sends.len(), 1);
    assert_eq!(kick.sends[0].to, MixerTrackIndex(1));
    assert!((kick.sends[0].level - 0.25).abs() < 1e-6);
    assert!((kick.volume - 0.125).abs() < 1e-6);
    assert!((kick.pan + 0.5).abs() < 1e-6);
    assert_eq!(
        kick.effects[0].processor.processor.as_str(),
        studio_plugin::builtin::LIMITER_ID
    );
    assert_eq!(tracks[3].name, "Insert 3");
}

#[test]
fn reports_missing_samples() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&fl9_song().finish(96), dir.path());
    assert_eq!(imported.missing_samples.len(), 1);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("Sample for \"Kick\" not found")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn imports_from_a_path_and_validates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Night.flp");
    std::fs::write(&path, fl9_song().finish(96)).unwrap();
    let imported = import_flp(&path).unwrap();
    assert_eq!(imported.project.channels.len(), 3);
    let error = import_flp(&dir.path().join("none.flp")).unwrap_err();
    assert!(matches!(error, crate::ProjectError::Io { .. }));
}

#[test]
fn never_panics_on_cut_or_garbage_bytes() {
    let song = fl9_song().finish(96);
    for end in 0..song.len() {
        let _ = import_flp_bytes(&song[..end], Path::new("."), "x");
    }
    let cut = import_flp_bytes(&song[..song.len() - 3], Path::new("."), "x").unwrap();
    assert!(cut.warnings.iter().any(|line| line.contains("cut short")));
    // A fixed pseudo-random sequence, so failures repeat.
    let mut state: u32 = 0x1234_5678;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for _ in 0..300 {
        let mut bytes = song.clone();
        for _ in 0..(next() % 16 + 1) {
            let at = usize::try_from(next()).unwrap() % bytes.len();
            bytes[at] = u8::try_from(next() & 0xff).unwrap();
        }
        let _ = import_flp_bytes(&bytes, Path::new("."), "x");
        let mut noise = Writer::fl9().finish(96);
        noise.extend((0..256).map(|_| u8::try_from(next() & 0xff).unwrap()));
        let _ = import_flp_bytes(&noise, Path::new("."), "x");
    }
}

/// Imports the file named by `FLP_TEST_FILE` and prints what came out.
/// Skipped when the variable is unset.
#[test]
fn imports_a_real_file() {
    let Some(path) = std::env::var_os("FLP_TEST_FILE") else {
        return;
    };
    let imported = import_flp(Path::new(&path)).expect("import");
    let project = &imported.project;
    println!("tempo: {} BPM", project.tempo.0);
    println!(
        "time signature: {}/{}",
        project.time_signature.numerator, project.time_signature.denominator
    );
    println!("name: {}", project.meta.name);
    for channel in &project.channels {
        let kind = match &channel.kind {
            ChannelKind::Sampler { sample, .. } => format!("sampler {sample:?}"),
            ChannelKind::AudioClip { .. } => "audio clip".to_owned(),
            ChannelKind::Instrument { processor } => processor.processor.to_string(),
            ChannelKind::Layer { children } => format!("layer of {}", children.len()),
        };
        println!(
            "channel {:?}: {kind}, vol {:.2}, pan {:.2}, insert {}",
            channel.name, channel.volume, channel.pan, channel.mixer_track.0
        );
    }
    for pattern in &project.patterns {
        let notes: usize = pattern.lanes.iter().map(|lane| lane.notes.len()).sum();
        println!(
            "pattern {:?}: {} lanes, {notes} notes",
            pattern.name,
            pattern.lanes.len()
        );
    }
    let used: std::collections::BTreeSet<_> = project
        .playlist
        .clips
        .iter()
        .map(|clip| clip.track)
        .collect();
    let end = project
        .playlist
        .clips
        .iter()
        .map(|clip| clip.start.0 + clip.length.0)
        .max()
        .unwrap_or(0);
    println!(
        "playlist: {} clips on {} tracks, ends at bar {}",
        project.playlist.clips.len(),
        used.len(),
        end / u64::from(PPQ * 4)
    );
    for (index, track) in project.mixer.tracks.iter().enumerate() {
        if !track.effects.is_empty() {
            let effects: Vec<_> = track
                .effects
                .iter()
                .map(|slot| {
                    slot.name
                        .clone()
                        .unwrap_or_else(|| slot.processor.processor.to_string())
                })
                .collect();
            println!("insert {index} {:?}: {effects:?}", track.name);
        }
    }
    println!("missing samples: {}", imported.missing_samples.len());
    for warning in &imported.warnings {
        println!("warning: {warning}");
    }
    assert!(!project.channels.is_empty());
    assert!(!project.patterns.is_empty());
}
