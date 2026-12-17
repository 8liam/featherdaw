#![allow(clippy::unwrap_used, reason = "test")]

use std::sync::Arc;

use studio_core::{EngineCommand, SamplePool};
use studio_plugin::{ProcessSetup, Registry};

use super::*;
use crate::{compile_offline, load_project, save_project};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

#[test]
fn every_builtin_template_saves_loads_and_compiles() {
    let dir = tempfile::tempdir().unwrap();
    for template in BuiltinTemplate::ALL {
        let project = template.project();
        let path = dir.path().join(format!("{}.osp", template.name()));
        save_project(&project, &path).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.project, project, "{}", template.name());
        let processors = loaded.project.processors().count();
        let (_, commands) = compile_offline(
            &loaded.project,
            &SamplePool::default(),
            Arc::new(Registry::with_builtins()),
            SETUP,
        );
        let installed = commands
            .iter()
            .filter(|command| matches!(command, EngineCommand::InstallProcessor { .. }))
            .count();
        assert_eq!(installed, processors, "{}", template.name());
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, EngineCommand::RemoveProcessor { .. })),
            "{}",
            template.name()
        );
    }
}

#[test]
fn templates_differ_and_names_round_trip() {
    for template in BuiltinTemplate::ALL {
        assert_eq!(BuiltinTemplate::from_name(template.name()), Some(template));
    }
    assert_eq!(
        BuiltinTemplate::from_name(" hip HOP "),
        Some(BuiltinTemplate::HipHop)
    );
    let empty = BuiltinTemplate::Empty.project();
    assert!(empty.channels.is_empty());
    assert!(empty.patterns.is_empty());
    assert_eq!(empty.playlist.tracks.len(), 16);
    let basic = BuiltinTemplate::Basic.project();
    assert_eq!(basic.mixer.tracks[0].effects.len(), 1);
    let trap = BuiltinTemplate::Trap.project();
    let house = BuiltinTemplate::House.project();
    assert!((trap.tempo.0 - 140.0).abs() < f64::EPSILON);
    assert!((house.tempo.0 - 124.0).abs() < f64::EPSILON);
    assert_eq!(trap.playlist.clips.len(), 1);
    assert_eq!(trap.patterns[0].lanes.len(), 2);
    assert_ne!(trap.patterns[0].lanes, house.patterns[0].lanes);
}

#[test]
fn template_names_are_checked() {
    for bad in ["", "  ", "a/b", "a\\b", "..", ".hidden", "a:b", "x\ny"] {
        assert!(check_template_name(bad).is_err(), "{bad:?}");
    }
    check_template_name("My trap 2").unwrap();
    assert!(check_template_name(&"x".repeat(65)).is_err());
}

#[test]
fn user_templates_save_list_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("templates");
    assert!(list_user_templates(&folder).is_empty());
    let project = BuiltinTemplate::House.project();
    let path = save_user_template(&project, &folder, "Deep").unwrap();
    assert_eq!(path, folder.join("Deep.osp"));
    save_user_template(&BuiltinTemplate::Empty.project(), &folder, "acid").unwrap();
    std::fs::write(folder.join("notes.txt"), "x").unwrap();
    assert_eq!(list_user_templates(&folder), ["acid", "Deep"]);
    let loaded = load_user_template(&folder, "Deep").unwrap();
    assert_eq!(loaded.project, project);
    assert!(matches!(
        load_user_template(&folder, "missing"),
        Err(crate::ProjectError::TemplateNotFound(_))
    ));
    assert!(save_user_template(&project, &folder, "../escape").is_err());
}
