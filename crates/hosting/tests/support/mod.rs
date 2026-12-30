//! A plugin that crashes, hangs or changes itself on command.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use studio_host_common::{PluginDescriptor, PluginFormat, PluginKind};
use studio_plugin::{
    Controller, EventKind, ParamChange, ParamChangeKind, ParamDescriptor, ParamId, ParamKind,
    ParamUnit, PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorFactory, ProcessorInfo,
    ProcessorInstance, ProcessorState, StateBlob,
};

/// CLAP id of the test plugin.
pub const TEST_ID: &str = "test.sandbox";
/// Output level.
pub const GAIN: ParamId = ParamId(0);
/// Makes the plugin do one of the `COMMAND_` values.
pub const COMMAND: ParamId = ParamId(1);
/// Its value becomes the plugin's only state byte.
pub const STATE: ParamId = ParamId(2);
/// Presses the key with this character in the open editor. 0 lets go of
/// every key, a negative value of the one with its character.
pub const KEY: ParamId = ParamId(3);
/// Abort in the next block.
pub const COMMAND_CRASH: f64 = 1.0;
/// Never finish the next block.
pub const COMMAND_HANG: f64 = 2.0;
/// Panic in the next block.
pub const COMMAND_PANIC: f64 = 3.0;
/// Print to standard output in the next block.
pub const COMMAND_PRINT: f64 = 4.0;
/// Take `SLOW_BLOCK` for the next block.
pub const COMMAND_SLOW: f64 = 5.0;
/// Far longer than a block plays.
pub const SLOW_BLOCK: Duration = Duration::from_millis(200);
/// State that aborts while loading.
pub const CRASHING_STATE: &[u8] = b"crash";
/// Output of a held note, added to the input.
pub const NOTE_LEVEL: f32 = 0.5;
/// Latency the plugin reports.
pub const LATENCY: u32 = 7;

pub fn descriptor() -> PluginDescriptor {
    PluginDescriptor {
        format: PluginFormat::Clap,
        format_id: TEST_ID.into(),
        name: "Test".into(),
        vendor: "Test".into(),
        version: String::new(),
        kind: PluginKind::Effect,
        category: String::new(),
        path: PathBuf::new(),
    }
}

pub struct TestFactory(ProcessorInfo);

impl TestFactory {
    pub fn shared() -> Arc<dyn ProcessorFactory> {
        Arc::new(Self(descriptor().info()))
    }
}

struct TestProcessor {
    gain: f64,
    held: usize,
}

struct TestController {
    params: Vec<ParamDescriptor>,
    state: Vec<u8>,
    changes: Vec<ParamChange>,
    editor_open: bool,
}

fn param(id: ParamId, name: &'static str, max: f64, default: f64) -> ParamDescriptor {
    ParamDescriptor {
        id,
        name: name.into(),
        min: 0.0,
        max,
        default,
        kind: ParamKind::Stepped {
            unit: ParamUnit::None,
        },
    }
}

impl ProcessorFactory for TestFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        if state.blob.0 == CRASHING_STATE {
            std::process::abort();
        }
        Ok(ProcessorInstance {
            processor: Box::new(TestProcessor {
                gain: state.param(GAIN).unwrap_or(1.0),
                held: 0,
            }),
            controller: Box::new(TestController {
                params: vec![
                    param(GAIN, "Gain", 2.0, 1.0),
                    param(COMMAND, "Command", 9.0, 0.0),
                    param(STATE, "State", 255.0, 0.0),
                    ParamDescriptor {
                        min: -127.0,
                        ..param(KEY, "Key", 127.0, 0.0)
                    },
                ],
                state: state.blob.0.clone(),
                changes: Vec::new(),
                editor_open: false,
            }),
        })
    }
}

impl Processor for TestProcessor {
    fn prepare(&mut self, _: &ProcessSetup) {}

    fn reset(&mut self) {
        self.held = 0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        for event in block.events {
            match event.kind {
                EventKind::Param { id, value } => self.set_param(id, value),
                EventKind::NoteOn(_) => self.held += 1,
                EventKind::NoteOff(_) => self.held = self.held.saturating_sub(1),
                EventKind::AllNotesOff => self.held = 0,
                EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
            }
        }
        let note = self.held as f32 * NOTE_LEVEL;
        for (output, input) in block.outputs.iter_mut().zip(block.inputs) {
            for (output, input) in output.iter_mut().zip(input) {
                *output = input * self.gain as f32 + note;
            }
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        match id {
            GAIN => self.gain = value,
            COMMAND if value == COMMAND_CRASH => std::process::abort(),
            COMMAND if value == COMMAND_HANG => loop {
                std::thread::park();
            },
            #[allow(clippy::panic, reason = "what the test asks for")]
            COMMAND if value == COMMAND_PANIC => panic!("told to panic"),
            COMMAND if value == COMMAND_SLOW => std::thread::sleep(SLOW_BLOCK),
            COMMAND if value == COMMAND_PRINT => println!("noise from the plugin"),
            _ => {}
        }
    }

    fn latency(&self) -> u32 {
        LATENCY
    }

    fn accepts_notes(&self) -> bool {
        true
    }
}

impl Controller for TestController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn format_value(&self, _: ParamId, value: f64) -> String {
        format!("about {value}")
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(StateBlob(self.state.clone()))
    }

    fn host_param_changed(&mut self, id: ParamId, value: f64) {
        if id == KEY && self.editor_open {
            let code = value.abs() as u8;
            if value > 0.0 {
                studio_host_common::press_key(code.into(), code.into(), false);
            } else if value < 0.0 {
                studio_host_common::lift_key(code.into());
            } else {
                studio_host_common::release_keys();
            }
        }
        if id == STATE {
            self.state = vec![value as u8];
            // Moves its own gain too, as a plugin's editor would.
            self.changes.push(ParamChange {
                id: GAIN,
                value: 0.5,
                kind: ParamChangeKind::Value,
            });
        }
    }

    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        out.append(&mut self.changes);
    }

    fn has_editor(&self) -> bool {
        true
    }

    fn open_editor(&mut self, _: &str) -> Result<(), PluginError> {
        self.editor_open = true;
        Ok(())
    }

    fn close_editor(&mut self) {
        self.editor_open = false;
        studio_host_common::release_keys();
    }

    fn editor_open(&self) -> bool {
        self.editor_open
    }

    fn editor_focused(&self) -> bool {
        self.editor_open
    }
}
