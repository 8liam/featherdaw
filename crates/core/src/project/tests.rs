use super::*;
use crate::color::Rgb;
use crate::config::*;
use crate::ids::{ChannelId, MixerTrackIndex, NoteId, PatternId};
use crate::time::{Tick, TimeSignature};

#[test]
fn default_project_matches_the_template() {
    let project = Project::new_default();
    assert_eq!(project.tempo.0, DEFAULT_TEMPO);
    assert_eq!(project.time_signature.numerator, 4);
    assert_eq!(project.patterns.len(), 1);
    assert_eq!(project.patterns[0].name, "Pattern 1");
    let names: Vec<_> = project.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Kick", "Clap", "Hat", "Snare"]);
    assert_eq!(project.playlist.tracks.len(), DEFAULT_PLAYLIST_TRACKS);
    assert_eq!(project.mixer.tracks.len(), MAX_MIXER_TRACKS);
    assert!(project.mixer_track(MixerTrackIndex(32)).is_some());
    assert!(project.mixer_track(MixerTrackIndex(33)).is_none());
}

#[test]
fn ids_stay_unique_across_serialization() {
    let mut project = Project::new_default();
    let first = project.allocate_id();
    let json = serde_json::to_string(&project).unwrap();
    let mut loaded: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, project);
    assert!(loaded.allocate_id() > first);
}

#[test]
fn auto_length_rounds_up_to_a_bar_and_is_at_least_one() {
    let signature = TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    let mut pattern = Pattern::numbered(PatternId(1), 1);
    assert_eq!(pattern.length_ticks(signature), Tick(288));
    pattern.lanes = vec![PatternLane {
        channel: ChannelId(1),
        notes: vec![Note {
            id: NoteId(1),
            start: Tick(288),
            length: Tick(24),
            key: 60,
            velocity: 1.0,
            pan: 0.0,
            muted: true,
            expr: Default::default(),
        }],
    }];
    assert_eq!(pattern.length_ticks(signature), Tick(576));
    pattern.length = PatternLength::Steps(5);
    assert_eq!(pattern.length_ticks(signature), Tick(120));
}

fn plain_note() -> Note {
    Note {
        id: NoteId(7),
        start: Tick(0),
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
        expr: NoteExpression::default(),
    }
}

#[test]
fn notes_saved_without_expression_load_with_defaults() {
    let json = r#"{"id":7,"start":0,"length":24,"key":60,"velocity":0.8,"pan":0.0,"muted":false}"#;
    let note: Note = serde_json::from_str(json).unwrap();
    assert_eq!(note, plain_note());
    assert!(!serde_json::to_string(&note).unwrap().contains("expr"));
}

#[test]
fn note_expression_round_trips() {
    let note = Note {
        expr: NoteExpression {
            release: 0.25,
            mod_x: 0.1,
            mod_y: 0.9,
            glide: Glide::Slide,
            color: NoteColor::new(3),
            fine_pitch: -35.0,
            group: Some(2),
            accent: false,
            curves: None,
        },
        ..plain_note()
    };
    let json = serde_json::to_string(&note).unwrap();
    assert_eq!(serde_json::from_str::<Note>(&json).unwrap(), note);
}

#[test]
fn note_color_wraps_into_the_sixteen_groups() {
    assert_eq!(NoteColor::new(NOTE_COLOR_GROUPS + 2), NoteColor(2));
}

#[test]
fn monitoring_follows_mode_input_and_arm() {
    let mut track = MixerTrack::new("Insert", Rgb(0));
    assert!(!track.monitoring());
    track.monitor = MonitorMode::On;
    assert!(!track.monitoring(), "no input");
    track.input = Some(0);
    assert!(track.monitoring());
    track.monitor = MonitorMode::Auto;
    assert!(!track.monitoring(), "auto needs the arm");
    track.armed = true;
    assert!(track.monitoring());
    track.monitor = MonitorMode::Off;
    assert!(!track.monitoring());
}

#[test]
fn recording_fields_are_left_out_of_saved_tracks_until_set() {
    let mut track = MixerTrack::new("Insert", Rgb(0));
    let json = serde_json::to_string(&track).unwrap();
    assert!(!json.contains("armed") && !json.contains("input") && !json.contains("monitor"));
    track.armed = true;
    track.input = Some(2);
    track.monitor = MonitorMode::Auto;
    let json = serde_json::to_string(&track).unwrap();
    assert_eq!(serde_json::from_str::<MixerTrack>(&json).unwrap(), track);
}

#[test]
fn monitor_routes_list_monitoring_inserts_only() {
    let mut project = Project::new_default();
    let tracks = &mut project.mixer.tracks;
    for index in [0, 2, 5] {
        tracks[index].input = Some(index as u8);
        tracks[index].monitor = MonitorMode::On;
    }
    tracks[3].input = Some(1);
    tracks[3].monitor = MonitorMode::Auto;
    let routes = project.mixer.monitor_routes();
    let listed: Vec<_> = routes.iter().map_while(|route| *route).collect();
    assert_eq!(
        listed,
        vec![
            crate::audio::MonitorRoute { track: 2, pair: 2 },
            crate::audio::MonitorRoute { track: 5, pair: 5 },
        ]
    );
    project.mixer.tracks[3].armed = true;
    assert_eq!(
        project.mixer.monitor_routes()[1].map(|route| route.track),
        Some(3)
    );
}
