# Processors and plugins

Instruments and mixer effects are processors. The API lives in `crates/plugin` (`studio-plugin`) and has no gpui, IO or engine dependency, so built-ins and future CLAP, VST3 and AU hosts all implement the same traits.

## Pieces

| Type | Thread | Role |
|------|--------|------|
| `Processor` | audio, after `prepare` | Renders blocks and applies events |
| `Controller` | UI | Parameter list, value text, state chunk for saving |
| `ProcessorFactory` | UI | Creates a `ProcessorInstance` (processor plus controller) from saved state |
| `Registry` | UI | Factories keyed by a stable string id |
| `ProcessorHost` (`studio-project`) | UI | Keeps one instance per instrument channel and effect slot in step with the project |

```rust
pub trait Processor: Send {
    fn prepare(&mut self, setup: &ProcessSetup);          // UI thread, allocate here
    fn reset(&mut self);
    fn process(&mut self, block: &mut ProcessBlock<'_>);
    fn set_param(&mut self, id: ParamId, value: f64);
    fn latency(&self) -> u32 { 0 }
    fn realtime_safe(&self) -> bool { true }
}

pub trait Controller {
    fn params(&self) -> &[ParamDescriptor];
    fn format_value(&self, id: ParamId, value: f64) -> String { /* from the descriptor */ }
    fn save_blob(&mut self) -> StateBlob { StateBlob::default() }
}

pub trait ProcessorFactory: Send + Sync {
    fn info(&self) -> &ProcessorInfo;                     // id, name, vendor, Instrument or Effect
    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError>;
}
```

`ProcessBlock` carries `frames`, planar stereo `inputs` and `outputs` (separate buffers, `CHANNELS = 2`), the block's `events` sorted by `offset`, and `TransportInfo` (playing, tempo, position in beats, beats per bar). Instruments overwrite the outputs and get silent inputs. Effects read the inputs and write the outputs.

Events are `NoteOn` and `NoteOff` (key, velocity, MIDI channel, optional note id), `AllNotesOff` and `Param { id, value }`, each at a frame offset inside the block. Inside the crate, `builtin/segments.rs` splits a block at event offsets so the built-ins get sample-accurate changes without writing that loop each time.

## Parameters and state

A `ParamDescriptor` has a numeric `ParamId`, a name, `min`, `max`, `default` and a kind: `Continuous { unit, curve }`, `Stepped`, `Choice { labels }` or `Toggle`. Values are plain `f64` in the parameter's own units, as in CLAP. `to_normalized` and `from_normalized` map to a 0 to 1 knob position (logarithmic curves included), `clamp` rounds discrete kinds and `format` writes the display text.

A project stores each processor as a `ProcessorConfig`: the processor id plus `ProcessorState`, which holds the parameter values that were set (sorted by id; unset ones use the default) and an opaque `StateBlob` (base64 in JSON). On load the factory restores the blob first, then applies the saved values with `set_param`. Before a save, `ProcessorHost::capture_blobs` asks each controller for `save_blob`.

A processor whose id is not registered keeps its config untouched through load and save. Its instrument channel is silent, its effect slot is skipped, and the editor shows the error.

## Real-time rules

- `prepare` and `create` run on the UI thread. Allocate buffers there.
- `process`, `reset` and `set_param` must not allocate, lock or block. The engine tests run them inside `assert_no_alloc`.
- A processor that cannot promise this returns `false` from `realtime_safe`. The engine then wraps its calls in an allocation permit (behind the engine's `alloc-check` feature) instead of aborting. Hosted plugins should report `false` unless the format guarantees otherwise.
- Instances move to the audio thread in `EngineCommand::InstallProcessor` and come back in `Garbage::Processor`, so they are dropped on the UI thread.

## How the host drives a processor

1. An edit changes the project (`Edit::AddEffect`, `SetProcessorParam`, `SetProcessor` and the rest go through undo).
2. `EngineBridge` calls `ProcessorHost::sync`. New, re-kinded or blob-changed processors are created, prepared and sent with `InstallProcessor`. Removed ones get `RemoveProcessor`. A change in parameter values only sends `SetProcessorParam`.
3. `compile_song` gives each instrument channel and enabled effect its engine slot, then the song is swapped in.
4. The renderer queues notes from patterns, the playlist and the typing keyboard as events with their offsets. It runs instruments into the channel voice path, then runs each insert's chain before its fader. Mix is `dry * (1 - mix) + wet * mix`.
5. Knob drags in the editor send `SetProcessorParam` through the command ring with no allocation, then commit one `Edit::SetProcessorParam` on release.

Offline export builds fresh instances with `studio_project::compile_offline` so a render never shares state with live playback.

## Adding a processor

Built-ins: add a folder under `crates/plugin/src/builtin/`, implement `Processor` and a parameter list, wrap them in the crate's `BuiltinFactory` and list it in `builtin::factories()`, with an id under `openstudio.`. The synth (`openstudio.synth`) and delay (`openstudio.delay`) are small examples.

Hosted plugins: implement `ProcessorFactory` per scanned plugin and `Registry::register` it at startup. Use the id prefixes in `config.rs` (`clap:`, `vst3:`, `au:`) followed by the format's own stable id. The controller and processor of one instance usually share the plugin object: keep the main-thread calls in the controller and the audio-thread calls in the processor, and pass parameter changes the plugin makes itself back to the UI with a lock-free queue.

## Limits today

- Latency is reported but not compensated.
- Stereo only, with no sidechain inputs.
- No plugin windows. The generic editor builds knobs from the descriptors and opens as a modal dialog.
- If the command ring drops an install, the bridge reinstalls every processor on the next tick.
- Effect mix changes apply on release through a recompile. There is no live mix command.
