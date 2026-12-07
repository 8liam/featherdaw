use super::*;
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
        }],
    }];
    assert_eq!(pattern.length_ticks(signature), Tick(576));
    pattern.length = PatternLength::Steps(5);
    assert_eq!(pattern.length_ticks(signature), Tick(120));
}
