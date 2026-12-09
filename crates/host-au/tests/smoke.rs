//! Lists Audio Units and runs Apple's AUDelay and DLSMusicDevice directly.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]

use studio_plugin::{
    Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorState, TransportInfo,
};

#[test]
fn apple_units_render() {
    let plugins = studio_host_au::list_plugins();
    eprintln!("{} audio units", plugins.len());
    if !cfg!(target_os = "macos") {
        return;
    }
    let setup = ProcessSetup {
        sample_rate: 48_000,
        max_block_frames: 512,
    };
    for name in ["AUDelay", "DLSMusicDevice"] {
        let descriptor = plugins.iter().find(|p| p.name == name).expect(name).clone();
        let factory = studio_host_au::factory(descriptor.clone()).unwrap();
        let mut instance = factory
            .create_prepared(&ProcessorState::default(), &setup)
            .unwrap();
        let input: Vec<f32> = (0..512).map(|i| if i < 64 { 0.5 } else { 0.0 }).collect();
        let (mut left, mut right) = (vec![0.0_f32; 512], vec![0.0_f32; 512]);
        let note = NoteEvent {
            key: 60,
            velocity: 0.8,
            channel: 0,
            note_id: None,
        };
        let mut energy = 0.0_f64;
        for block in 0..40 {
            let events = [Event {
                offset: 0,
                kind: EventKind::NoteOn(note),
            }];
            let mut b = ProcessBlock {
                frames: 512,
                inputs: [&input, &input],
                outputs: [&mut left, &mut right],
                events: if block == 0 { &events } else { &[] },
                transport: TransportInfo::default(),
            };
            instance.processor.process(&mut b);
            energy += left.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
        }
        let blob = instance
            .controller
            .save_blob()
            .expect("state saves")
            .0
            .len();
        eprintln!(
            "{} {} params {} blob {blob} energy {energy:.3} latency {}",
            descriptor.format_id,
            descriptor.name,
            instance.controller.params().len(),
            instance.processor.latency()
        );
        assert!(energy > 0.0);
    }
}
