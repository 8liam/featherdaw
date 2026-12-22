//! Loads the clack example plugins when `FEATHERDAW_TEST_PLUGINS` points at
//! a folder holding them. Skipped otherwise.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]

use std::path::PathBuf;

use studio_host_clap::{ClapFactory, find_plugins, scan_file};
use studio_plugin::{
    Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorState, TransportInfo,
};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

fn plugins() -> Option<Vec<PathBuf>> {
    let dir = PathBuf::from(std::env::var_os("FEATHERDAW_TEST_PLUGINS")?);
    Some(find_plugins(&[dir]))
}

#[test]
fn scans_and_renders() {
    let Some(files) = plugins() else {
        eprintln!("FEATHERDAW_TEST_PLUGINS not set, skipped");
        return;
    };
    for file in files {
        let found = scan_file(&file).unwrap();
        for descriptor in found {
            let factory = ClapFactory::shared(descriptor.clone());
            let mut instance = factory
                .create_prepared(&ProcessorState::default(), &SETUP)
                .unwrap();
            let input = vec![0.5_f32; 512];
            let (mut left, mut right) = (vec![0.0_f32; 512], vec![0.0_f32; 512]);
            let note = NoteEvent {
                key: 60,
                velocity: 0.8,
                channel: 0,
                note_id: None,
                glide: Default::default(),
                fine_pitch: 0.0,
            };
            let events = [Event {
                offset: 10,
                kind: EventKind::NoteOn(note),
            }];
            let mut peak = 0.0_f32;
            for _ in 0..8 {
                let mut block = ProcessBlock {
                    frames: 512,
                    inputs: [&input, &input],
                    outputs: [&mut left, &mut right],
                    sidechain: None,
                    events: &events,
                    transport: TransportInfo {
                        playing: true,
                        tempo: 120.0,
                        position_beats: 0.0,
                        beats_per_bar: 4,
                    },
                };
                instance.processor.process(&mut block);
                peak = left.iter().fold(peak, |p, s| p.max(s.abs()));
            }
            let params = instance.controller.params().len();
            let blob = instance
                .controller
                .save_blob()
                .expect("state saves")
                .0
                .len();
            eprintln!(
                "{} ({:?}) params {params} blob {blob} editor {} peak {peak}",
                descriptor.name,
                descriptor.kind,
                instance.controller.has_editor()
            );
        }
    }
}
