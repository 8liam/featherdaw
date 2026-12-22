use std::path::Path;

use studio_core::{ChannelKind, ClipSource, Glide, MixerTrackIndex, PPQ, Tick};

use super::config::*;
use super::{
    FlpError, FlpImport, import_flp, import_flp_bytes, import_flp_bytes_in,
    import_flp_with_library, is_flp_file,
};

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
    bytes.extend((MIXER_PLACE_BASE_OLD + insert * MIXER_PLACE_STRIDE + slot).to_le_bytes());
    bytes.extend(value.to_le_bytes());
    bytes
}

/// Imports as if no FL install were on this computer.
fn import(bytes: &[u8], folder: &Path) -> FlpImport {
    import_flp_bytes_in(bytes, folder, "song", &[]).expect("import")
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
    let first = lane.notes[0].clone();
    assert_eq!(first.start, Tick(0));
    assert_eq!(first.key, 127, "key 200 is clamped");
    let second = lane.notes[1].clone();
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
    let note = imported.project.patterns[0].lanes[0].notes[0].clone();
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

/// One sampler channel playing the sample at `path`.
fn sampler_song(path: &str) -> Vec<u8> {
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, TYPE_SAMPLER)
        .text(SAMPLE_PATH, path)
        .text(CHANNEL_NAME_OLD, "Drum");
    w.finish(96)
}

fn sample_path(imported: &FlpImport) -> &Path {
    let sample = match imported.project.channels[0].kind {
        ChannelKind::Sampler { sample, .. } => sample,
        _ => None,
    }
    .expect("a sampler with a sample");
    &imported
        .project
        .samples
        .iter()
        .find(|candidate| candidate.id == sample)
        .unwrap()
        .path
}

#[test]
fn reports_missing_samples() {
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&sampler_song("C:\\Samples\\Mine\\Thing.wav"), dir.path());
    assert_eq!(imported.missing_samples.len(), 1);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("Sample for \"Drum\" not found")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn missing_factory_drums_play_bundled_stand_ins() {
    let dir = tempfile::tempdir().unwrap();
    let packs = studio_library::packs::root().expect("bundled packs");
    for (path, expected) in [
        (
            "\\Patches\\Packs\\Drums\\Kicks\\Big_Kick_2.wav",
            "Drums/Kicks/Kick - Deep.wav",
        ),
        (
            "%FLStudioFactoryData%\\Data\\Patches\\Packs\\Hats\\Open_Hat.wav",
            "Drums/Hats/Hat - Open.wav",
        ),
        (
            "\\Patches\\Packs\\Legacy\\Clap_1.wav",
            "Drums/Claps/Clap - Tight.wav",
        ),
    ] {
        let imported = import(&sampler_song(path), dir.path());
        assert!(imported.missing_samples.is_empty(), "{path}");
        assert_eq!(sample_path(&imported), packs.join(expected));
        assert!(
            imported
                .warnings
                .iter()
                .any(|line| line.contains("comes with FL Studio")),
            "{:?}",
            imported.warnings
        );
    }
    // A factory sample with no stand-in stays missing.
    let imported = import(
        &sampler_song("\\Patches\\Packs\\Vocals\\Shout.wav"),
        dir.path(),
    );
    assert_eq!(imported.missing_samples.len(), 1);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("not found") && line.contains("comes with FL Studio")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn finds_factory_samples_in_an_fl_install() {
    let dir = tempfile::tempdir().unwrap();
    let install = tempfile::tempdir().unwrap();
    let kick = install.path().join("Data/Patches/Packs/Kick_1.wav");
    std::fs::create_dir_all(kick.parent().unwrap()).unwrap();
    std::fs::write(&kick, b"RIFF").unwrap();
    for path in [
        "\\Patches\\Packs\\Kick_1.wav",
        "%FLStudioFactoryData%\\Data\\Patches\\Packs\\Kick_1.wav",
    ] {
        let imported = import_flp_bytes_in(
            &sampler_song(path),
            dir.path(),
            "song",
            &[install.path().to_path_buf()],
        )
        .unwrap();
        assert!(imported.missing_samples.is_empty(), "{path}");
        assert_eq!(sample_path(&imported), kick);
    }
}

#[test]
fn library_folders_are_searched_before_a_stand_in() {
    let dir = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    let kick = library.path().join("drums/Big_Kick_2.wav");
    std::fs::create_dir_all(kick.parent().unwrap()).unwrap();
    std::fs::write(&kick, b"RIFF").unwrap();
    let path = dir.path().join("song.flp");
    std::fs::write(
        &path,
        sampler_song("\\Patches\\Packs\\Drums\\Big_Kick_2.wav"),
    )
    .unwrap();
    let imported = import_flp_with_library(&path, &[library.path().to_path_buf()]).unwrap();
    assert!(imported.missing_samples.is_empty());
    assert_eq!(
        sample_path(&imported).canonicalize().unwrap(),
        kick.canonicalize().unwrap()
    );
    assert!(
        !imported
            .warnings
            .iter()
            .any(|line| line.contains("comes with FL Studio")),
        "{:?}",
        imported.warnings
    );
}

/// FL SoundFont player state: a header, then the `.sf2` path as a length
/// byte and its text, then more settings.
fn soundfont_state(path: &str) -> Vec<u8> {
    let mut state = fields(&[2, 1, 0, 128, 128, 0]);
    state.extend([0xff; 32]);
    state.push(u8::try_from(path.len()).unwrap());
    state.extend(path.as_bytes());
    state.extend([0xff; 8]);
    state
}

fn soundfont_song(path: &str) -> Vec<u8> {
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "Fruity soundfont player")
        .data(PLUGIN_DATA, &soundfont_state(path))
        .text(CHANNEL_NAME_OLD, "Strings");
    w.finish(96)
}

fn atlas_patch(imported: &FlpImport) -> studio_plugin::builtin::AtlasPatch {
    let config = imported.project.channels[0]
        .processor()
        .expect("an instrument");
    assert_eq!(config.processor.as_str(), studio_plugin::builtin::ATLAS_ID);
    let state = studio_plugin::builtin::AtlasState::from_blob(&config.state.blob).unwrap();
    state.layers[0].clone().expect("a patch on layer 1")
}

#[test]
fn soundfont_player_becomes_atlas_with_its_soundfont() {
    use studio_plugin::builtin::AtlasPatch;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Warm Strings.sf2"), b"RIFF").unwrap();
    let imported = import(&soundfont_song("C:\\Fonts\\Warm Strings.sf2"), dir.path());
    assert_eq!(
        atlas_patch(&imported),
        AtlasPatch::File {
            path: dir.path().join("Warm Strings.sf2"),
            preset: 0,
        }
    );
    // Not on this computer: the built-in patch closest to its name.
    let imported = import(
        &soundfont_song("\\Patches\\Soundfonts\\STR_Ensemble.sf2"),
        dir.path(),
    );
    assert_eq!(
        atlas_patch(&imported),
        AtlasPatch::Builtin {
            name: "Soft Pad".to_owned(),
        }
    );
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("SoundFont was not found")),
        "{:?}",
        imported.warnings
    );
    assert!(
        !imported
            .warnings
            .iter()
            .any(|line| line.contains("no FeatherDAW match")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn carries_soundgoodizer_settings_over() {
    let mut w = Writer::fl9();
    w.dword(INSERT_COLOR, 0)
        .text(PLUGIN_INTERNAL_NAME, "Soundgoodizer")
        .data(PLUGIN_DATA, &fields(&[3, 2, 750]))
        .dword(INSERT_OUTPUT, 0);
    let dir = tempfile::tempdir().unwrap();
    let imported = import(&w.finish(96), dir.path());
    let effect = &imported.project.mixer.tracks[0].effects[0].processor;
    assert_eq!(
        effect.processor.as_str(),
        studio_plugin::builtin::MAXIMIZER_ID
    );
    close(setting(effect, "Style"), 2.0, 1e-9);
    close(setting(effect, "Amount"), 0.75, 1e-9);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("Soundgoodizer was replaced")
                && line.contains("with its settings")),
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
            let set: usize = track
                .effects
                .iter()
                .map(|slot| slot.processor.state.params.len())
                .sum();
            println!(
                "insert {index} {:?}: {effects:?}, {set} settings carried over",
                track.name
            );
        }
    }
    let detuned = project
        .patterns
        .iter()
        .flat_map(|pattern| &pattern.lanes)
        .flat_map(|lane| &lane.notes)
        .filter(|note| note.expr.fine_pitch != 0.0)
        .count();
    let automation_clips = project
        .playlist
        .clips
        .iter()
        .filter(|clip| matches!(clip.source, ClipSource::Automation { .. }))
        .count();
    println!(
        "automation: {} envelopes, {automation_clips} clips; fine-pitched notes: {detuned}",
        project.automation.len()
    );
    println!("missing samples: {}", imported.missing_samples.len());
    for warning in &imported.warnings {
        println!("warning: {warning}");
    }
    assert!(!project.channels.is_empty());
    assert!(!project.patterns.is_empty());
}

/// Little-endian 32-bit fields, as FL saves plugin states.
fn fields(values: &[i32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// A playlist item with a raw start offset.
fn item_at(position: u32, base: u16, index: u16, length: u32, rvidx: u16, offset: u32) -> Vec<u8> {
    let mut bytes = item(position, base, index, length, rvidx, 0);
    bytes[24..28].copy_from_slice(&offset.to_le_bytes());
    bytes
}

/// A mixer parameter at an explicit place word.
fn param_at(id: u8, place: u16, value: i32) -> Vec<u8> {
    let mut bytes = vec![0; 4];
    bytes.extend([id, 0]);
    bytes.extend(place.to_le_bytes());
    bytes.extend(value.to_le_bytes());
    bytes
}

/// An automation clip's data: points of (beats since the last, value, mode).
fn automation(points: &[(f64, f64, u8)]) -> Vec<u8> {
    let mut bytes = vec![0; AUTOMATION_HEADER_SIZE];
    let count = u32::try_from(points.len()).unwrap();
    bytes[AUTOMATION_COUNT_OFFSET..].copy_from_slice(&count.to_le_bytes());
    for (delta, value, mode) in points {
        bytes.extend(delta.to_le_bytes());
        bytes.extend(value.to_le_bytes());
        bytes.extend(0.0f32.to_le_bytes());
        bytes.extend([*mode, 0, 0, 0]);
    }
    bytes.extend([0; 8]);
    bytes
}

/// An automation link from clip channel `clip` to `target`.
fn link(clip: u16, target: u32) -> Vec<u8> {
    let mut bytes = vec![0; 20];
    bytes[2..4].copy_from_slice(&clip.to_le_bytes());
    bytes[8..12].copy_from_slice(&target.to_le_bytes());
    bytes
}

/// The value a stand-in got for its parameter `name`, if one was set.
fn setting(config: &studio_plugin::ProcessorConfig, name: &str) -> Option<f64> {
    let registry = studio_plugin::Registry::with_builtins();
    let instance = registry
        .get(&config.processor)
        .unwrap()
        .create(&Default::default())
        .unwrap();
    let id = instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .expect("a parameter with this name")
        .id;
    config.state.param(id)
}

fn close(actual: Option<f64>, expected: f64, tolerance: f64) {
    let actual = actual.expect("a value");
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not {expected}"
    );
}

/// A slot with its plugin and saved state.
fn slot(w: &mut Writer, index: u16, plugin: &str, state: &[u8]) {
    w.word(SLOT_INDEX, index)
        .text(PLUGIN_INTERNAL_NAME, plugin)
        .data(PLUGIN_DATA, state);
}

#[test]
fn carries_effect_settings_over() {
    let mut w = Writer::fl20();
    w.dword(TEMPO, 120_000);
    // EQ 2: version, levels, frequencies, widths, types, orders, main.
    let mut eq = vec![8, 600, 0, -300, 0, 0, 0, 0];
    eq.extend([37_114, 10_000, 20_000, 30_000, 40_000, 50_000, 60_000]);
    eq.extend([32_768; 7]);
    eq.extend([5, 6, 6, 0, 6, 6, 7]);
    eq.extend([2; 7]);
    eq.push(-250);
    slot(&mut w, 0, "Fruity Parametric EQ 2", &fields(&eq));
    let mut reverb = fields(&[
        10_001, 75, 40, 48, 50, 100, 30, 221, 100, 500, 32, 128, 64, 128, 684, 1_024,
    ]);
    reverb.extend([0, 0]);
    slot(&mut w, 1, "Fruity Reeverb 2", &reverb);
    let mut delay = vec![
        1, 6_000, 2, 1, 0, 96, 3_000, 500, 6_000, 3_000, 0, 0, 0, 3_000, 0,
    ];
    delay.extend([
        3_000, 0, 3_000, 3_000, 0, 0, 0, 60_000, 6_000, 6_000, 0, 6_000,
    ]);
    slot(&mut w, 2, "Fruity Delay 3", &fields(&delay));
    let limiter = [
        7, 1_000, 1_000, 500, 1_115, 3, 5_000, 3, 2_882, 1_000, 0, 0, 0, 6_666, 1, 650, 1_000, 0,
        4_187,
    ];
    slot(&mut w, 3, "Fruity Limiter", &fields(&limiter));
    slot(&mut w, 4, "Fruity Soft Clipper", &fields(&[64, 128]));
    slot(
        &mut w,
        5,
        "Fruity Fast Dist",
        &fields(&[128, 5, 1, 64, 128]),
    );
    slot(&mut w, 6, "Fruity Compressor", &fields(&[1, 2, 3]));
    let mut broken = eq.clone();
    broken[22] = 9;
    slot(&mut w, 7, "Fruity Parametric EQ 2", &fields(&broken));
    w.dword(INSERT_OUTPUT, u32::MAX);
    let imported = import(&w.finish(96), Path::new("."));
    let effects = &imported.project.mixer.tracks[0].effects;
    let config = |index: usize| &effects[index].processor;

    let eq = config(0);
    close(setting(eq, "Low cut type"), 1.0, 0.0);
    close(setting(eq, "Low cut gain"), 6.0, 1e-9);
    close(setting(eq, "Low cut freq"), 1_000.0, 1.0);
    close(setting(eq, "Low cut Q"), 1.15, 1e-9);
    close(setting(eq, "Peak 1 gain"), -3.0, 1e-9);
    close(setting(eq, "Peak 1 Q"), 0.72, 1e-9);
    close(setting(eq, "Peak 2 on"), 0.0, 0.0);
    close(setting(eq, "High cut type"), 3.0, 0.0);
    close(setting(eq, "Output"), -2.5, 1e-9);

    let reverb = config(1);
    close(setting(reverb, "Size"), 0.5, 1e-9);
    close(setting(reverb, "Decay"), 3_000.0, 1e-9);
    close(setting(reverb, "Predelay"), 125.0, 1e-9);
    close(setting(reverb, "Diffusion"), 0.8, 1e-9);
    close(setting(reverb, "Damping"), 0.0, 1e-9);
    close(setting(reverb, "Width"), 0.5, 1e-9);
    close(setting(reverb, "Mix"), 0.5, 1e-9);
    close(setting(reverb, "Mod depth"), 0.5, 1e-9);
    close(setting(reverb, "Early"), (11f64.sqrt() - 1.0) / 10.0, 1e-9);

    let delay = config(2);
    close(setting(delay, "Time"), 250.0, 1e-9);
    close(setting(delay, "Feedback"), 0.5, 1e-9);
    close(setting(delay, "Mix"), 0.5, 1e-9);
    close(setting(delay, "Ping-pong"), 1.0, 0.0);

    let limiter = config(3);
    close(setting(limiter, "Gain"), 0.0, 1e-9);
    close(setting(limiter, "Ceiling"), -8.73, 0.01);
    close(setting(limiter, "Lookahead"), 2.0, 0.01);
    close(setting(limiter, "Release"), 42.77, 0.01);

    let clipper = config(4);
    close(setting(clipper, "Threshold"), -6.02, 0.01);
    close(setting(clipper, "Output"), 0.0, 1e-9);

    let dist = config(5);
    close(setting(dist, "Shape"), 1.0, 0.0);
    close(setting(dist, "Drive"), 6.02, 0.01);
    close(setting(dist, "Mix"), 0.5, 1e-9);
    close(setting(dist, "Output"), 0.0, 1e-9);

    assert!(config(6).state.params.is_empty());
    assert!(config(7).state.params.is_empty());
    let warned = |text: &str| imported.warnings.iter().any(|line| line.contains(text));
    assert!(
        warned("Fruity Limiter was replaced by FeatherDAW's Limiter with its settings, except"),
        "{:?}",
        imported.warnings
    );
    assert!(warned(
        "Fruity Compressor was replaced by FeatherDAW's Compressor; its settings were not carried over."
    ));
    assert!(warned("in a layout FeatherDAW does not read"));
}

#[test]
fn carries_3x_osc_settings_over() {
    let mut state = vec![14, 0, 3, 0, 0, 0, 0];
    state.extend([64, -64, 1, -12, 25, 0, 0]);
    state.extend([0, 0, 5, 12, -10, 0, 0]);
    state.extend([0, 0]);
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "3x Osc")
        .data(PLUGIN_DATA, &fields(&state));
    let imported = import(&w.finish(96), Path::new("."));
    let config = imported.project.channels[0].processor().unwrap();
    close(setting(config, "Osc 1 Wave"), 2.0, 0.0);
    close(setting(config, "Osc 1 Level"), 0.72, 1e-9);
    close(setting(config, "Osc 2 Wave"), 1.0, 0.0);
    close(setting(config, "Osc 2 Coarse"), -12.0, 0.0);
    close(setting(config, "Osc 2 Fine (cents)"), 25.0, 1e-9);
    close(setting(config, "Osc 2 Level"), 0.36, 1e-9);
    close(setting(config, "Osc 2 Pan"), -1.0, 1e-9);
    close(setting(config, "Osc 3 Wave"), 4.0, 0.0);
    close(setting(config, "Osc 3 Coarse"), 12.0, 0.0);
    close(setting(config, "Osc 3 Level"), 0.0, 1e-9);
}

#[test]
fn turns_automation_clips_into_envelopes() {
    let mut w = Writer::fl20();
    let insert_one = (MIXER_PLACE_BASE + MIXER_PLACE_STRIDE) as u32;
    let mixer_volume = (insert_one << 16) | u32::from(TARGET_MIXER_MARK) | u32::from(PARAM_VOLUME);
    w.data(AUTOMATION_LINK, &link(1, u32::from(TARGET_CHANNEL_VOLUME)))
        .data(AUTOMATION_LINK, &link(2, mixer_volume))
        .data(AUTOMATION_LINK, &link(3, TARGET_TEMPO))
        .data(AUTOMATION_LINK, &link(4, u32::from(TARGET_PLUGIN_PARAM)));
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, TYPE_SAMPLER)
        .text(PLUGIN_NAME, "Kick");
    let clips: [(u16, &str, Vec<u8>); 4] = [
        (
            1,
            "Fade",
            automation(&[(0.0, 0.0, 0), (2.0, 0.781_25, CURVE_HOLD)]),
        ),
        (2, "Bus", automation(&[(0.0, 0.8, 0)])),
        (3, "Speed", automation(&[(0.0, 0.214_843_75, 0)])),
        (4, "Knob", automation(&[(0.0, 0.5, 0)])),
    ];
    for (number, name, data) in &clips {
        w.word(CHANNEL_NEW, *number)
            .byte(CHANNEL_TYPE, TYPE_AUTOMATION)
            .text(PLUGIN_NAME, name)
            .data(AUTOMATION_DATA, data);
    }
    let base = 20_480;
    w.data(
        PLAYLIST_ITEMS,
        &item_at(0, base, 1, 384, WIDE_PLAYLIST_LAST, 1.0f32.to_bits()),
    );
    w.dword(INSERT_OUTPUT, u32::MAX)
        .dword(INSERT_OUTPUT, u32::MAX);
    let imported = import(&w.finish(96), Path::new("."));
    let project = &imported.project;
    assert_eq!(project.automation.len(), 3, "{:?}", imported.warnings);

    let fade = &project.automation[0];
    assert_eq!(fade.name, "Fade");
    assert_eq!(
        fade.target,
        studio_core::AutomationTarget::Channel {
            channel: project.channels[0].id,
            param: studio_core::ChannelAutomation::Volume,
        }
    );
    assert_eq!(fade.points[1].time, Tick(2 * u64::from(PPQ)));
    assert_eq!(fade.points[1].shape, studio_core::CurveShape::Hold);
    let unity = 1.0 / studio_core::CHANNEL_VOLUME_MAX;
    assert!((fade.points[1].value - unity).abs() < 1e-6);

    let bus = &project.automation[1];
    assert_eq!(
        bus.target,
        studio_core::AutomationTarget::MixerTrack {
            track: MixerTrackIndex(1),
            param: studio_core::MixerAutomation::Volume,
        }
    );
    let scale = crate::automation_scale(bus.target, None).unwrap();
    assert!((scale.to_plain(f64::from(bus.points[0].value)) - 1.0).abs() < 1e-3);

    let speed = &project.automation[2];
    assert_eq!(speed.target, studio_core::AutomationTarget::Tempo);
    let scale = crate::automation_scale(speed.target, None).unwrap();
    let bpm = scale.to_plain(f64::from(speed.points[0].value));
    assert!((bpm - 120.0).abs() < 0.01, "{bpm}");

    let clip = &project.playlist.clips[0];
    assert_eq!(
        clip.source,
        ClipSource::Automation {
            automation: fade.id,
            offset: Tick(u64::from(PPQ)),
        }
    );
    assert!(
        imported.warnings.iter().any(|line| line
            .contains("\"Knob\" was not imported: FeatherDAW cannot automate plugin parameters")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn turns_pattern_control_points_into_pattern_envelopes() {
    let mut controls = Vec::new();
    for (position, param, value) in [
        (0u32, 0u16, 5_000i32),
        (96, 0, 10_000),
        (48, 1, 12_800),
        (0, 99, 1),
    ] {
        controls.extend(position.to_le_bytes());
        controls.extend(param.to_le_bytes());
        controls.extend(0u16.to_le_bytes());
        controls.extend(value.to_le_bytes());
    }
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, TYPE_SAMPLER)
        .text(CHANNEL_NAME_OLD, "Kick");
    w.word(PATTERN_NEW, 1)
        .data(PATTERN_NOTES, &note(0, 0, 24, 60, 100, 64))
        .data(PATTERN_CONTROLS, &controls);
    let mut items = item(0, 0, 0x6000, 384, BLOCK_ROW_BASE - 1, 0);
    items.extend(item(768, 0, 0x6000, 384, BLOCK_ROW_BASE - 1, 0));
    w.data(PLAYLIST_ITEMS, &items);
    let imported = import(&w.finish(96), Path::new("."));
    let project = &imported.project;
    assert_eq!(project.automation.len(), 2);
    let volume = &project.automation[0];
    assert_eq!(volume.name, "Pattern 1 Kick volume");
    assert_eq!(volume.points.len(), 2);
    assert_eq!(volume.points[1].time, Tick(96));
    assert_eq!(volume.points[0].shape, studio_core::CurveShape::Hold);
    let half = 0.5 / studio_core::CHANNEL_VOLUME_MAX;
    assert!((volume.points[0].value - half).abs() < 1e-6);
    let pan = &project.automation[1];
    assert!((pan.points[0].value - 1.0).abs() < 1e-6, "full right");

    let pattern = project.patterns[0].id;
    assert_eq!(volume.pattern, Some(pattern));
    assert_eq!(pan.pattern, Some(pattern));
    let automation_clips = project
        .playlist
        .clips
        .iter()
        .filter(|clip| matches!(clip.source, ClipSource::Automation { .. }))
        .count();
    assert_eq!(automation_clips, 0, "pattern envelopes need no clips");
    assert_eq!(project.playlist.clips.len(), 2);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.starts_with("1 pattern control points were dropped"))
    );
}

#[test]
fn keeps_note_fine_pitch() {
    let mut detuned = note(0, 0, 24, 60, 100, 64);
    detuned[16] = NOTE_FINE_PITCH_CENTRE + 30;
    let mut flat = note(0, 1, 24, 60, 100, 64);
    flat[16] = NOTE_FINE_PITCH_CENTRE - 50;
    detuned.extend(flat);
    let mut w = Writer::fl9();
    w.word(CHANNEL_NEW, 0).byte(CHANNEL_TYPE, TYPE_SAMPLER);
    w.word(CHANNEL_NEW, 1)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "3x Osc");
    w.word(PATTERN_NEW, 1).data(PATTERN_NOTES, &detuned);
    let imported = import(&w.finish(96), Path::new("."));
    let lanes = &imported.project.patterns[0].lanes;
    assert!((lanes[0].notes[0].expr.fine_pitch - 30.0).abs() < 1e-6);
    assert!((lanes[1].notes[0].expr.fine_pitch + 50.0).abs() < 1e-6);
    // 3x Osc becomes Tri Osc, which plays fine pitch, so nothing is lost.
    assert!(
        !imported
            .warnings
            .iter()
            .any(|line| line.contains("notes with fine pitch")),
        "{:?}",
        imported.warnings
    );
}

/// A mono 16-bit WAV of `frames` silent frames.
fn wav(rate: u32, frames: u32) -> Vec<u8> {
    let data = frames * 2;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 2).to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    bytes.extend(vec![0; data as usize]);
    bytes
}

#[test]
fn reads_clip_start_offsets() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Vox.wav"), wav(48_000, 48_000)).unwrap();
    let mut w = Writer::fl20();
    w.word(PATTERN_NEW, 1)
        .data(PATTERN_NOTES, &note(0, 0, 96, 60, 100, 64));
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 4)
        .text(SAMPLE_PATH, "Vox.wav");
    w.word(CHANNEL_NEW, 1)
        .byte(CHANNEL_TYPE, 4)
        .text(SAMPLE_PATH, "Gone.wav");
    let base = 20_480;
    let mut items = item_at(0, base, base + 1, 384, WIDE_PLAYLIST_LAST, 48);
    items.extend(item_at(
        0,
        base,
        0,
        384,
        WIDE_PLAYLIST_LAST - 1,
        500.0f32.to_bits(),
    ));
    items.extend(item_at(
        0,
        base,
        1,
        384,
        WIDE_PLAYLIST_LAST - 2,
        500.0f32.to_bits(),
    ));
    w.data(PLAYLIST_ITEMS, &items);
    let imported = import(&w.finish(96), dir.path());
    let sources: Vec<_> = imported
        .project
        .playlist
        .clips
        .iter()
        .map(|clip| clip.source)
        .collect();
    assert!(matches!(
        sources[0],
        ClipSource::Pattern { offset, .. } if offset == Tick(48)
    ));
    assert!(matches!(
        sources[1],
        ClipSource::Audio {
            offset_frames: 24_000,
            ..
        }
    ));
    let fallback = u64::from(FALLBACK_SAMPLE_RATE) / 2;
    assert!(matches!(
        sources[2],
        ClipSource::Audio { offset_frames, .. } if offset_frames == fallback
    ));
}

#[test]
fn moves_high_inserts_into_free_tracks() {
    let mut w = Writer::fl20();
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, TYPE_SAMPLER)
        .byte(CHANNEL_ROUTED_TO, 40);
    let mut to_master = vec![0u8; 41];
    to_master[0] = 1;
    for index in 0..=40 {
        if index == 40 {
            w.text(INSERT_NAME, "Vox bus");
        }
        w.data(INSERT_ROUTING, &to_master)
            .dword(INSERT_OUTPUT, u32::MAX);
    }
    let place = MIXER_PLACE_BASE + 40 * MIXER_PLACE_STRIDE;
    w.data(MIXER_PARAMS, &param_at(PARAM_VOLUME, place, 6_400));
    let imported = import(&w.finish(96), Path::new("."));
    let project = &imported.project;
    assert_eq!(project.channels[0].mixer_track, MixerTrackIndex(1));
    let track = &project.mixer.tracks[1];
    assert_eq!(track.name, "Vox bus");
    assert!((track.volume - 0.125).abs() < 1e-6, "{}", track.volume);
    assert!(
        imported
            .warnings
            .iter()
            .any(|line| line.contains("40 to 1")),
        "{:?}",
        imported.warnings
    );
}

#[test]
fn imports_the_first_arrangement() {
    let mut w = Writer::fl20();
    w.word(PATTERN_NEW, 1)
        .data(PATTERN_NOTES, &note(0, 0, 96, 60, 100, 64));
    w.word(CHANNEL_NEW, 0).byte(CHANNEL_TYPE, TYPE_SAMPLER);
    let base = 20_480;
    w.word(ARRANGEMENT_NEW, 0)
        .text(ARRANGEMENT_NAME, "Main")
        .data(
            PLAYLIST_ITEMS,
            &item(0, base, base + 1, 384, WIDE_PLAYLIST_LAST, 0),
        )
        .data(TRACK_DATA, &[0; 4])
        .text(TRACK_NAME, "Lead");
    w.word(ARRANGEMENT_NEW, 1)
        .text(ARRANGEMENT_NAME, "Radio edit")
        .data(
            PLAYLIST_ITEMS,
            &item(960, base, base + 1, 96, WIDE_PLAYLIST_LAST - 3, 0),
        )
        .data(TRACK_DATA, &[0; 4])
        .text(TRACK_NAME, "Other");
    let imported = import(&w.finish(96), Path::new("."));
    let playlist = &imported.project.playlist;
    assert_eq!(playlist.clips.len(), 1);
    assert_eq!(playlist.clips[0].start, Tick(0));
    assert_eq!(playlist.tracks[0].name, "Lead");
    assert!(playlist.tracks.iter().all(|track| track.name != "Other"));
    assert!(
        imported.warnings.iter().any(|line| line
            == "Only the first of 2 arrangements was imported; not imported: Radio edit."),
        "{:?}",
        imported.warnings
    );
}

/// The target word of plugin parameter `index` in mixer slot `slot` of
/// insert `insert`.
fn slot_param(insert: u16, slot: u16, index: u16) -> u32 {
    let place = u32::from(MIXER_PLACE_BASE + insert * MIXER_PLACE_STRIDE + slot);
    (place << TARGET_PLACE_SHIFT) | u32::from(TARGET_PLUGIN_PARAM | index)
}

/// The target word of a mixer setting of insert `insert`.
fn mixer_setting(insert: u16, id: u8) -> u32 {
    let place = u32::from(MIXER_PLACE_BASE + insert * MIXER_PLACE_STRIDE);
    (place << TARGET_PLACE_SHIFT) | u32::from(TARGET_MIXER_MARK) | u32::from(id)
}

/// A song whose automation clips drive plugin parameters and mixer
/// settings: Soft Clipper, Fast Dist, Fruity Compressor and a VST on master.
fn plugin_automation_song() -> Writer {
    let mut w = Writer::fl20();
    let links = [
        (1, slot_param(0, 0, 1)),
        (2, slot_param(0, 1, 3)),
        (3, slot_param(0, 2, 2)),
        (4, slot_param(0, 3, 0)),
        (5, mixer_setting(1, PARAM_ROUTE_FIRST)),
        (6, mixer_setting(1, PARAM_SLOT_MIX)),
        (7, slot_param(0, 9, 0)),
        (8, u32::from(TARGET_PLUGIN_PARAM | 4)),
        (9, mixer_setting(1, PARAM_PAN)),
        (9, mixer_setting(1, PARAM_ROUTE_FIRST)),
    ];
    for (clip, target) in links {
        w.data(AUTOMATION_LINK, &link(clip, target));
    }
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "3x Osc");
    let names = [
        "Clip out", "Dist mix", "Squash", "Serum", "Send", "Slot mix", "Empty", "Osc", "Pan",
    ];
    for (number, name) in (1..).zip(names) {
        w.word(CHANNEL_NEW, number)
            .byte(CHANNEL_TYPE, TYPE_AUTOMATION)
            .text(PLUGIN_NAME, name)
            .data(
                AUTOMATION_DATA,
                &automation(&[(0.0, 0.8, 0), (1.0, 0.5, CURVE_HOLD), (1.0, 0.0, 0)]),
            );
    }
    slot(&mut w, 0, "Fruity Soft Clipper", &fields(&[100, 128]));
    slot(
        &mut w,
        1,
        "Fruity Fast Dist",
        &fields(&[128, 10, 0, 128, 128]),
    );
    slot(&mut w, 2, "Fruity Compressor", &fields(&[1, 2, 3]));
    w.word(SLOT_INDEX, 3)
        .text(PLUGIN_INTERNAL_NAME, WRAPPER_NAME)
        .text(PLUGIN_NAME, "Serum");
    w.dword(INSERT_OUTPUT, u32::MAX)
        .dword(INSERT_OUTPUT, u32::MAX);
    w
}

#[test]
fn automates_mapped_plugin_parameters() {
    let imported = import(&plugin_automation_song().finish(96), Path::new("."));
    let project = &imported.project;
    let effects = &project.mixer.tracks[0].effects;
    let registry = studio_plugin::Registry::with_builtins();
    let descriptor = |slot: usize, name: &str| {
        registry
            .get(&effects[slot].processor.processor)
            .unwrap()
            .create(&Default::default())
            .unwrap()
            .controller
            .params()
            .iter()
            .find(|param| param.name == name)
            .cloned()
            .unwrap()
    };
    let envelope = |name: &str| {
        project
            .automation
            .iter()
            .find(|automation| automation.name == name)
            .expect("an envelope with this name")
    };
    let plain = |automation: &studio_core::Automation, param, at: usize| {
        let scale = crate::automation_scale(automation.target, Some(&param)).unwrap();
        scale.to_plain(f64::from(automation.points[at].value))
    };

    // Soft Clipper post gain: 0.8 of 0 to 160 is FL's unity, 0 dB.
    let clip = envelope("Clip out");
    let output = descriptor(0, "Output");
    assert_eq!(
        clip.target,
        studio_core::AutomationTarget::Processor {
            owner: studio_core::ProcessorKey::Effect(effects[0].id),
            param: output.id,
        }
    );
    assert!(plain(clip, output.clone(), 0).abs() < 0.05);
    assert_eq!(clip.points[1].shape, studio_core::CurveShape::Hold);
    assert_eq!(clip.points[1].time, Tick(u64::from(PPQ)));
    // At zero, the quietest output.
    assert!((plain(clip, output, 2) - output_floor(&descriptor(0, "Output"))).abs() < 0.05);

    // Fast Dist mix: halfway is half wet.
    let mix = envelope("Dist mix");
    let param = descriptor(1, "Mix");
    assert_eq!(
        mix.target,
        studio_core::AutomationTarget::Processor {
            owner: studio_core::ProcessorKey::Effect(effects[1].id),
            param: param.id,
        }
    );
    assert!((plain(mix, param.clone(), 1) - 0.5).abs() < 1e-3);
    assert!((plain(mix, param, 0) - 0.8).abs() < 1e-3);

    let warned = |text: &str| imported.warnings.iter().any(|line| line.contains(text));
    for text in [
        "\"Squash\" was not imported: FeatherDAW cannot automate parameter 2 of Fruity Compressor.",
        "\"Serum\" was not imported: FeatherDAW cannot automate parameter 0 of Serum.",
        "\"Send\" was not imported: FeatherDAW cannot automate the level of an insert's main \
         output route.",
        "\"Slot mix\" was not imported: FeatherDAW cannot automate settings that were not \
         imported.",
        "\"Empty\" was not imported: FeatherDAW cannot automate plugin parameters.",
        "\"Osc\" was not imported: FeatherDAW cannot automate parameter 4 of 3x Osc.",
        "\"Pan\" also drives the level of an insert's main output route, which FeatherDAW \
         cannot automate",
    ] {
        assert!(warned(text), "{text}: {:?}", imported.warnings);
    }
    let pan = envelope("Pan");
    assert_eq!(
        pan.target,
        studio_core::AutomationTarget::MixerTrack {
            track: MixerTrackIndex(1),
            param: studio_core::MixerAutomation::Pan,
        }
    );
    assert_eq!(project.automation.len(), 3, "{:?}", imported.warnings);
}

#[test]
fn automates_send_levels_and_slot_switches_and_mix() {
    let mut w = Writer::fl20();
    let links = [
        (1, mixer_setting(2, PARAM_ROUTE_FIRST + 1)),
        (2, mixer_setting(0, PARAM_SLOT_ENABLED)),
        (3, mixer_setting(0, PARAM_SLOT_MIX)),
    ];
    for (clip, target) in links {
        w.data(AUTOMATION_LINK, &link(clip, target));
    }
    w.word(CHANNEL_NEW, 0)
        .byte(CHANNEL_TYPE, 2)
        .text(PLUGIN_INTERNAL_NAME, "3x Osc");
    for (number, name) in (1..).zip(["Send", "Reverb on", "Reverb mix"]) {
        w.word(CHANNEL_NEW, number)
            .byte(CHANNEL_TYPE, TYPE_AUTOMATION)
            .text(PLUGIN_NAME, name)
            .data(
                AUTOMATION_DATA,
                &automation(&[(0.0, 0.8, 0), (1.0, 0.25, CURVE_HOLD)]),
            );
    }
    // Master: a reverb in slot 0. Insert 1 to master; insert 2 to master,
    // with a send into insert 1.
    w.word(SLOT_INDEX, 0)
        .text(PLUGIN_INTERNAL_NAME, "Fruity Reeverb")
        .dword(INSERT_OUTPUT, 0);
    let mut to_master = vec![0u8; 4];
    to_master[0] = 1;
    w.text(INSERT_NAME, "Bus")
        .data(INSERT_ROUTING, &to_master)
        .dword(INSERT_OUTPUT, u32::MAX);
    let mut two_ways = to_master.clone();
    two_ways[1] = 1;
    w.text(INSERT_NAME, "Lead")
        .data(INSERT_ROUTING, &two_ways)
        .dword(INSERT_OUTPUT, u32::MAX);
    let imported = import(&w.finish(96), Path::new("."));
    let project = &imported.project;
    let envelope = |name: &str| {
        project
            .automation
            .iter()
            .find(|automation| automation.name == name)
            .expect("an envelope with this name")
    };
    let values = |automation: &studio_core::Automation| -> Vec<f32> {
        automation.points.iter().map(|point| point.value).collect()
    };
    let reverb = project.mixer.tracks[0].effects[0].id;

    let send = envelope("Send");
    assert_eq!(
        send.target,
        studio_core::AutomationTarget::SendLevel {
            track: MixerTrackIndex(2),
            to: MixerTrackIndex(1),
        }
    );
    // FL's full send level imports as unity, half of FeatherDAW's range.
    let halved: Vec<f32> = [0.8_f32, 0.25].iter().map(|level| level / 2.0).collect();
    assert_eq!(values(send), halved);

    let on = envelope("Reverb on");
    assert_eq!(
        on.target,
        studio_core::AutomationTarget::EffectSlot {
            slot: reverb,
            param: studio_core::SlotAutomation::Enabled,
        }
    );
    assert_eq!(values(on), [1.0, 0.0]);

    let mix = envelope("Reverb mix");
    assert_eq!(
        mix.target,
        studio_core::AutomationTarget::EffectSlot {
            slot: reverb,
            param: studio_core::SlotAutomation::Mix,
        }
    );
    assert_eq!(values(mix), [0.8, 0.25]);
}

/// The value FeatherDAW's output parameter takes for FL's silent setting:
/// the importer's floor, held inside the parameter's range.
fn output_floor(param: &studio_plugin::ParamDescriptor) -> f64 {
    param.clamp(super::plugin_config::CLIPPER_OUTPUT_FLOOR_DB)
}

#[test]
fn never_panics_on_garbled_automation() {
    let song = plugin_automation_song().finish(96);
    for end in 0..song.len() {
        let _ = import_flp_bytes(&song[..end], Path::new("."), "x");
    }
    let mut state: u32 = 0x9e37_79b9;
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
    }
    // Links and points with random targets, values and modes.
    for _ in 0..300 {
        let mut w = Writer::fl20();
        w.data(AUTOMATION_LINK, &link(1, next()));
        w.word(CHANNEL_NEW, 0)
            .byte(CHANNEL_TYPE, 2)
            .text(PLUGIN_INTERNAL_NAME, "3x Osc");
        let level = f64::from(next()) / f64::from(u32::MAX) * 4.0 - 2.0;
        let mode = u8::try_from(next() & 0xff).unwrap();
        w.word(CHANNEL_NEW, 1)
            .byte(CHANNEL_TYPE, TYPE_AUTOMATION)
            .data(
                AUTOMATION_DATA,
                &automation(&[
                    (f64::from(next() % 64), level, mode),
                    (f64::NAN, f64::INFINITY, 0),
                ]),
            );
        slot(
            &mut w,
            0,
            "Fruity Fast Dist",
            &fields(&[128, 10, 0, 128, 128]),
        );
        slot(&mut w, 1, "Fruity Soft Clipper", &fields(&[100, 128]));
        w.dword(INSERT_OUTPUT, u32::MAX);
        let imported = import_flp_bytes(&w.finish(96), Path::new("."), "x").unwrap();
        for automation in &imported.project.automation {
            assert!(
                automation
                    .points
                    .iter()
                    .all(|point| point.value.is_finite() && (0.0..=1.0).contains(&point.value))
            );
        }
    }
}
