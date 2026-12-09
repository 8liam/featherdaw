//! Loads the VST3 SDK example plugins when `OPENSTUDIO_TEST_PLUGINS` points at
//! a folder holding them. Skipped otherwise.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]

use std::path::PathBuf;

use studio_host_vst3::{Vst3Factory, find_plugins, scan_file};
use studio_plugin::{
    Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorState, TransportInfo,
};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

/// About 1.4 seconds, longer than the delay example's default time.
const BLOCKS: usize = 128;

fn plugins() -> Option<Vec<PathBuf>> {
    let dir = PathBuf::from(std::env::var_os("OPENSTUDIO_TEST_PLUGINS")?);
    Some(find_plugins(&[dir]))
}

#[test]
fn scans_and_renders() {
    let Some(files) = plugins() else {
        eprintln!("OPENSTUDIO_TEST_PLUGINS not set, skipped");
        return;
    };
    for file in files {
        let found = match scan_file(&file) {
            Ok(found) => found,
            Err(error) => {
                eprintln!("skipped {}: {}", file.display(), error.reason);
                continue;
            }
        };
        for descriptor in found {
            let factory = Vst3Factory::shared(descriptor.clone());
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
            };
            let events = [Event {
                offset: 10,
                kind: EventKind::NoteOn(note),
            }];
            let mut peak = 0.0_f32;
            for _ in 0..BLOCKS {
                let mut block = ProcessBlock {
                    frames: 512,
                    inputs: [&input, &input],
                    outputs: [&mut left, &mut right],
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
            // Restore what was saved into a second instance.
            let saved = ProcessorState {
                params: Vec::new(),
                blob: instance.controller.save_blob().expect("state saves"),
            };
            factory.create_prepared(&saved, &SETUP).unwrap();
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
