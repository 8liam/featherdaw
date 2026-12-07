use super::*;
use crate::config::*;
use crate::ids::MixerTrackIndex;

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
