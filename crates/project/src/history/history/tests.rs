use studio_core::Bpm;

use super::*;

fn tempo(project: &mut Project, history: &mut History, bpm: f64) {
    let edit = Edit::SetTempo { tempo: Bpm(bpm) };
    let label = edit.label();
    history.record(label, studio_core::apply(project, edit).unwrap());
}

#[test]
fn undo_redo_toggle_and_new_edit() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let default = project.tempo;
    assert_eq!(history.undo(&mut project).unwrap(), None);
    tempo(&mut project, &mut history, 90.0);
    tempo(&mut project, &mut history, 100.0);
    let label = history.undo(&mut project).unwrap().unwrap();
    assert_eq!(project.tempo, Bpm(90.0));
    assert_eq!(history.undo(&mut project).unwrap(), Some(label.clone()));
    assert_eq!(project.tempo, default);
    assert_eq!(
        history.undo_toggle(&mut project).unwrap(),
        Some(label.clone())
    );
    assert_eq!(project.tempo, Bpm(90.0));
    assert_eq!(
        history.undo_toggle(&mut project).unwrap(),
        Some(label.clone())
    );
    assert_eq!(project.tempo, default);
    assert_eq!(history.redo(&mut project).unwrap(), Some(label));
    assert_eq!(project.tempo, Bpm(90.0));
    tempo(&mut project, &mut history, 120.0);
    assert_eq!(history.redo(&mut project).unwrap(), None);
}

#[test]
fn discards_the_oldest_history_entries() {
    let mut project = Project::new_default();
    let mut history = History::default();
    for index in 0..HISTORY_LIMIT + 2 {
        tempo(&mut project, &mut history, 20.0 + index as f64);
    }
    assert_eq!(history.undo_len(), HISTORY_LIMIT);
    for _ in 0..HISTORY_LIMIT {
        assert!(history.undo(&mut project).unwrap().is_some());
    }
    assert_eq!(history.undo(&mut project).unwrap(), None);
    assert_eq!(project.tempo, Bpm(21.0));
    for _ in 0..HISTORY_LIMIT {
        assert!(history.redo(&mut project).unwrap().is_some());
    }
    assert_eq!(history.redo(&mut project).unwrap(), None);
}

#[test]
fn rejected_inverse_stays_available() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let inverse = Edit::RemoveChannel {
        id: studio_core::ChannelId(u32::MAX),
    };
    history.record(inverse.label(), inverse);
    assert!(history.undo(&mut project).is_err());
    assert_eq!(history.undo_len(), 1);
    assert!(!history.toggle_will_redo());
}

#[test]
fn undo_back_to_the_saved_depth_is_clean() {
    let mut project = Project::new_default();
    let mut history = History::default();
    assert!(history.is_clean());
    tempo(&mut project, &mut history, 90.0);
    assert!(!history.is_clean());
    history.undo(&mut project).unwrap();
    assert!(history.is_clean());
    history.redo(&mut project).unwrap();
    history.mark_clean();
    tempo(&mut project, &mut history, 100.0);
    history.undo(&mut project).unwrap();
    assert!(history.is_clean());
    history.undo(&mut project).unwrap();
    assert!(!history.is_clean());
    // A new edit after undoing past the save drops the way back to it.
    tempo(&mut project, &mut history, 110.0);
    assert!(!history.is_clean());
    history.undo(&mut project).unwrap();
    assert!(!history.is_clean());
}
