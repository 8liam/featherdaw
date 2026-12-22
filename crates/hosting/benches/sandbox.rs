//! What the plugin sandbox costs on the app's audio thread.
//!
//! `cargo bench -p studio-hosting --bench sandbox` renders the same plugin in
//! this process and in a helper, one block per block period as an audio
//! device would, and prints the time of each `process` call. macOS also
//! measures an Audio Unit that ships with the system.

use std::process::ExitCode;

#[cfg(unix)]
#[allow(dead_code, reason = "shared with the tests")]
#[path = "../tests/support/mod.rs"]
mod support;

#[cfg(not(unix))]
fn main() -> ExitCode {
    println!("no sandbox on this platform");
    ExitCode::SUCCESS
}

#[cfg(unix)]
fn main() -> ExitCode {
    match bench::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
mod bench {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use studio_host_common::PluginDescriptor;
    use studio_hosting::{CatalogEntry, PluginCatalog, Sandbox, registry_with_plugins};
    use studio_plugin::{
        PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorConfig, ProcessorInstance,
        ProcessorState, TransportInfo,
    };

    use super::support;

    const RATE: u32 = 48_000;
    const NANOS: u64 = 1_000_000_000;
    const BLOCKS: usize = 3000;
    const WARM_UP: usize = 200;
    const SIZES: [usize; 4] = [64, 128, 256, 512];
    const INPUT: f32 = 0.25;

    struct Times {
        median: u128,
        p99: u128,
        max: u128,
        /// Blocks that came back silent.
        missed: usize,
    }

    fn measure(processor: &mut dyn Processor, frames: usize) -> Times {
        let input = vec![INPUT; frames];
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        let period = Duration::from_secs_f64(frames as f64 / f64::from(RATE));
        let mut times = Vec::with_capacity(BLOCKS);
        let mut missed = 0;
        let mut due = Instant::now();
        for index in 0..WARM_UP + BLOCKS {
            due += period;
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let mut block = ProcessBlock {
                frames,
                inputs: [&input, &input],
                outputs: [&mut left, &mut right],
                sidechain: None,
                events: &[],
                transport: TransportInfo::default(),
            };
            let started = Instant::now();
            processor.process(&mut block);
            let took = started.elapsed().as_nanos();
            if index >= WARM_UP {
                times.push(took);
                missed += usize::from(left.iter().all(|sample| *sample == 0.0));
            }
        }
        times.sort_unstable();
        Times {
            median: times[times.len() / 2],
            p99: times[times.len() * 99 / 100],
            max: times[times.len() - 1],
            missed,
        }
    }

    /// Measures on a thread of its own, with the priority a device gives its
    /// audio thread when `realtime`.
    fn on_thread(
        realtime: bool,
        period_ns: u64,
        instance: &mut ProcessorInstance,
        frames: usize,
    ) -> Times {
        let processor = &mut instance.processor;
        std::thread::scope(|scope| {
            let caller = scope.spawn(move || {
                if realtime {
                    studio_hosting::request_realtime(period_ns);
                }
                measure(processor.as_mut(), frames)
            });
            match caller.join() {
                Ok(times) => times,
                Err(panic) => std::panic::resume_unwind(panic),
            }
        })
    }

    fn compare(
        name: &str,
        descriptor: &PluginDescriptor,
        in_process: impl Fn(&ProcessSetup) -> Result<ProcessorInstance, PluginError>,
    ) -> Result<(), PluginError> {
        let catalog = PluginCatalog {
            entries: vec![CatalogEntry {
                format: descriptor.format,
                path: PathBuf::new(),
                modified: 0,
                result: Ok(vec![descriptor.clone()]),
            }],
        };
        let sandbox = Sandbox {
            helper: env!("CARGO_BIN_EXE_sandbox-test-helper").into(),
            by_default: true,
        };
        let registry = registry_with_plugins(&catalog, Some(&sandbox));
        let config = ProcessorConfig::new(descriptor.processor_id());
        for frames in SIZES {
            let setup = ProcessSetup {
                sample_rate: RATE,
                max_block_frames: frames,
            };
            let mut inside = in_process(&setup)?;
            let mut outside = registry.instantiate(&config, &setup)?;
            let period_ns = frames as u64 * NANOS / u64::from(RATE);
            let latency =
                i64::from(outside.processor.latency()) - i64::from(inside.processor.latency());
            for (caller, mode) in [
                ("normal", "in-process"),
                ("normal", "sandboxed"),
                ("realtime", "in-process"),
                ("realtime", "sandboxed"),
            ] {
                let instance = if mode == "sandboxed" {
                    &mut outside
                } else {
                    &mut inside
                };
                let times = on_thread(caller == "realtime", period_ns, instance, frames);
                println!(
                    "| {name} | {frames} | {caller} | {mode} | {} | {} | {} | {} | {} |",
                    times.median,
                    times.p99,
                    times.max,
                    times.missed,
                    if mode == "sandboxed" { latency } else { 0 },
                );
            }
        }
        Ok(())
    }

    pub(super) fn run() -> Result<(), PluginError> {
        println!(
            "| Plugin | Frames | Caller | Mode | Median ns | p99 ns | Max ns | Silent of {BLOCKS} | Added latency |"
        );
        println!("|---|---|---|---|---|---|---|---|---|");
        let test = support::TestFactory::shared();
        compare("test gain", &support::descriptor(), |setup| {
            test.create_prepared(&ProcessorState::default(), setup)
        })?;
        real()
    }

    /// Apple's low pass Audio Unit, on every Mac.
    #[cfg(target_os = "macos")]
    fn real() -> Result<(), PluginError> {
        const ID: &str = "aufx:lpas:appl";
        // SAFETY: no other thread reads the environment here.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("SANDBOX_REAL_PLUGINS", "1");
        }
        let plugins = studio_host_au::list_plugins();
        let Some(descriptor) = plugins.iter().find(|plugin| plugin.format_id == ID) else {
            println!("no {ID} here");
            return Ok(());
        };
        let Some(factory) = studio_host_au::factory(descriptor.clone()) else {
            return Ok(());
        };
        compare("AULowpass", descriptor, |setup| {
            factory.create_prepared(&ProcessorState::default(), setup)
        })
    }

    #[cfg(not(target_os = "macos"))]
    fn real() -> Result<(), PluginError> {
        Ok(())
    }
}
