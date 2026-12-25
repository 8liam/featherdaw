use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use super::config::*;
use super::convolver::{SpaceKernels, factory};
use super::impulse::ImpulseSettings;
use super::partitioned::Fft;
use crate::PluginError;
use crate::builtin::test_support::*;
use crate::registry::{ProcessorFactory, ProcessorInfo, ProcessorInstance};
use crate::state::{ProcessorState, StateBlob};

const SECOND: usize = SAMPLE_RATE as usize;
/// Seconds of CPU per second of audio for a 9 s stereo impulse. Workspace
/// crates build unoptimized in tests, which costs about 20 times.
const CPU_BUDGET: f64 = if cfg!(debug_assertions) { 8.0 } else { 0.25 };

/// The convolver factory created from a fixed state.
struct WithState(ProcessorInfo, ProcessorState);

fn with_state(state: ProcessorState) -> WithState {
    WithState(factory().info().clone(), state)
}

impl ProcessorFactory for WithState {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, _state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        factory().create(&self.1)
    }
}

/// Writes 16-bit PCM `channels` (equal lengths) as a wav file.
fn write_wav(path: &Path, rate: u32, channels: &[Vec<f32>]) {
    let count = channels.len() as u16;
    let frames = channels[0].len() as u32;
    let data = frames * u32::from(count) * 2;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(count) * 2).to_le_bytes());
    bytes.extend_from_slice(&(count * 2).to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for frame in 0..frames as usize {
        for channel in channels {
            let value = (channel[frame].clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut file = std::fs::File::create(path).expect("creates the wav");
    file.write_all(&bytes).expect("writes the wav");
}

fn file_settings(path: &Path, stretch: f64) -> ProcessorState {
    let settings = ImpulseSettings {
        file: Some(path.to_path_buf()),
        stretch,
    };
    ProcessorState {
        blob: settings.to_blob(),
        ..ProcessorState::default()
    }
}

/// A convolver playing a one-sample impulse file, fully wet.
fn unit_rig(dir: &Path) -> Rig {
    let path = dir.join("unit.wav");
    let mut unit = vec![0.0; 64];
    unit[0] = 1.0;
    write_wav(&path, SAMPLE_RATE, &[unit]);
    let mut rig = Rig::new(&with_state(file_settings(&path, STRETCH_DEFAULT)));
    rig.set(IMPULSE, IMPULSE_FILE as f64);
    rig.set(DRY, 0.0);
    rig.set(WET, 1.0);
    rig
}

fn assert_shifted(input: &[f32], output: &[f32], shift: usize) {
    assert!(output[..shift].iter().all(|sample| sample.abs() < 1.0e-5));
    for (index, (want, got)) in input.iter().zip(&output[shift..]).enumerate() {
        assert!(
            (want - got).abs() < 1.0e-5,
            "frame {index}: {want} vs {got}"
        );
    }
}

#[test]
fn a_unit_impulse_passes_the_input_after_the_latency() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut rig = unit_rig(dir.path());
    assert_eq!(rig.latency(), PARTITION as u32);
    let input = noise(0.5, 8_000, 3);
    let [left, right] = rig.run(&input, &input);
    assert_shifted(&input, &left, PARTITION);
    assert_shifted(&input, &right, PARTITION);
}

#[test]
fn the_dry_path_lines_up_with_the_wet_path() {
    let mut rig = Rig::new(&factory());
    rig.set(DRY, 1.0);
    rig.set(WET, 0.0);
    let input = noise(0.5, 4_000, 7);
    assert_shifted(&input, &rig.mono(&input), PARTITION);
}

#[test]
fn pre_delay_moves_the_wet_signal_later() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut rig = unit_rig(dir.path());
    rig.set(PREDELAY, 10.0);
    let input = noise(0.5, 4_000, 5);
    assert_shifted(&input, &rig.mono(&input), PARTITION + SECOND / 100);
}

#[test]
fn every_generated_space_rings_and_stays_finite() {
    for (choice, label) in IMPULSE_LABELS.iter().enumerate().take(IMPULSE_FILE) {
        let mut rig = Rig::new(&factory());
        rig.set(IMPULSE, choice as f64);
        rig.set(DRY, 0.0);
        rig.set(WET, 1.0);
        let output = rig.mono(&impulse(0, SECOND / 4));
        assert_finite(&output);
        let tail = rms(&output[PARTITION + SECOND / 20..]);
        assert!(tail > 1.0e-4, "{label}: tail {tail}");
    }
}

#[test]
fn the_loaded_file_choice_is_silent_without_a_file() {
    let mut rig = Rig::new(&factory());
    rig.set(IMPULSE, IMPULSE_FILE as f64);
    rig.set(DRY, 0.0);
    rig.set(WET, 1.0);
    assert!(peak(&rig.mono(&noise(0.5, 4_000, 2))) < 1.0e-6);
}

#[test]
fn stretch_lengthens_the_tail() {
    let late = |stretch: f64| {
        let settings = ImpulseSettings {
            file: None,
            stretch,
        };
        let state = ProcessorState {
            blob: settings.to_blob(),
            ..ProcessorState::default()
        };
        let mut rig = Rig::new(&with_state(state));
        rig.set(IMPULSE, 1.0);
        rig.set(DRY, 0.0);
        rig.set(WET, 1.0);
        let output = rig.mono(&impulse(0, SECOND * 2));
        rms(&output[PARTITION + SECOND..])
    };
    let (short, long) = (late(STRETCH_RANGE.0), late(STRETCH_RANGE.1));
    assert!(long > short * 10.0, "short {short}, long {long}");
}

#[test]
fn a_stereo_file_keeps_its_channels_apart() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("stereo.wav");
    let mut left = vec![0.0; 256];
    let mut right = vec![0.0; 256];
    left[0] = 0.5;
    right[100] = 0.5;
    write_wav(&path, SAMPLE_RATE, &[left, right]);
    let mut rig = Rig::new(&with_state(file_settings(&path, STRETCH_DEFAULT)));
    rig.set(IMPULSE, IMPULSE_FILE as f64);
    rig.set(DRY, 0.0);
    rig.set(WET, 1.0);
    let [out_left, out_right] = rig.run(&impulse(0, 2_000), &impulse(0, 2_000));
    let loudest = |samples: &[f32]| {
        samples
            .iter()
            .enumerate()
            .fold((0, 0.0_f32), |best, (index, sample)| {
                if sample.abs() > best.1 {
                    (index, sample.abs())
                } else {
                    best
                }
            })
            .0
    };
    assert_eq!(loudest(&out_left), PARTITION);
    assert_eq!(loudest(&out_right), PARTITION + 100);
}

#[test]
fn a_file_at_another_rate_is_resampled() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("half.wav");
    let mut taps = vec![0.0; 1_000];
    taps[0] = 0.7;
    taps[500] = 0.7;
    write_wav(&path, SAMPLE_RATE / 2, &[taps]);
    let mut rig = Rig::new(&with_state(file_settings(&path, STRETCH_DEFAULT)));
    rig.set(IMPULSE, IMPULSE_FILE as f64);
    rig.set(DRY, 0.0);
    rig.set(WET, 1.0);
    let output = rig.mono(&impulse(0, 4_000));
    // The second tap sits 500 frames in at half the rate: 1000 at ours.
    assert!(output[PARTITION + 1_000].abs() > 0.5);
    assert!(output[PARTITION + 500].abs() < 1.0e-3);
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn a_long_impulse_runs_well_inside_real_time() {
    let state = ProcessorState {
        blob: ImpulseSettings {
            file: None,
            stretch: STRETCH_RANGE.1,
        }
        .to_blob(),
        ..ProcessorState::default()
    };
    let mut rig = Rig::new(&with_state(state));
    rig.set(IMPULSE, 4.0);
    let input = noise(0.5, SECOND, 11);
    let start = Instant::now();
    let output = rig.mono(&input);
    let ratio = start.elapsed().as_secs_f64();
    assert_finite(&output);
    eprintln!("9 s stereo impulse: {ratio:.3} s of CPU per second of audio");
    assert!(ratio < CPU_BUDGET, "{ratio:.3} s per second of audio");
}

#[test]
fn settings_round_trip_through_the_blob() {
    assert!(ImpulseSettings::default().to_blob().is_empty());
    let settings = ImpulseSettings {
        file: Some("/tmp/space.wav".into()),
        stretch: 1.5,
    };
    assert_eq!(
        ImpulseSettings::from_blob(&settings.to_blob()).expect("reads"),
        settings
    );
    let wild = ImpulseSettings {
        file: None,
        stretch: 40.0,
    };
    let read = ImpulseSettings::from_blob(&wild.to_blob()).expect("reads");
    assert_eq!(read.stretch, STRETCH_RANGE.1);
    assert!(matches!(
        ImpulseSettings::from_blob(&StateBlob(b"not json".to_vec())),
        Err(PluginError::InvalidState { .. })
    ));
}

#[test]
fn a_missing_file_fails_to_create_and_the_blob_is_saved() {
    let missing = file_settings(Path::new("/nonexistent/space.wav"), 1.0);
    assert!(matches!(
        factory().create(&missing),
        Err(PluginError::CreateFailed { .. })
    ));
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("unit.wav");
    write_wav(&path, SAMPLE_RATE, &[vec![1.0, 0.0]]);
    let state = file_settings(&path, 1.25);
    let mut instance = factory().create(&state).expect("creates");
    assert_eq!(instance.controller.save_blob(), Some(state.blob));
}

#[test]
fn space_kernels_are_made_once_per_rate_and_stretch() {
    let rate = f64::from(SAMPLE_RATE);
    let mut fft = Fft::new();
    let mut kept = SpaceKernels::default();
    let first = kept.get(rate, 1.0, &mut fft);
    assert_eq!(first.len(), IMPULSE_FILE);
    assert!(Arc::ptr_eq(&first, &kept.get(rate, 1.0, &mut fft)));
    let stretched = kept.get(rate, 1.5, &mut fft);
    let slower = kept.get(rate / 2.0, 1.0, &mut fft);
    let partitions = |kernels: &Arc<Vec<_>>| {
        let [left, _]: &super::convolver::StereoKernel = &kernels[1];
        left.partitions()
    };
    assert!(partitions(&stretched) > partitions(&first));
    assert!(partitions(&slower) < partitions(&first));
    for step in 0..SPACE_KERNELS_KEPT {
        kept.get(rate / 4.0, 0.5 + step as f64 / 10.0, &mut fft);
    }
    // The first set was pushed out, so it is made again.
    assert!(!Arc::ptr_eq(&first, &kept.get(rate, 1.0, &mut fft)));
}

/// Prints how long creating a convolver takes.
#[test]
#[ignore = "prints timings"]
fn creation_timing() {
    let factory = factory();
    for run in 0..5 {
        let started = Instant::now();
        let mut instance = factory.create(&ProcessorState::default()).unwrap();
        instance.processor.prepare(&crate::ProcessSetup {
            sample_rate: SAMPLE_RATE,
            max_block_frames: 1024,
        });
        println!(
            "convolver {run}: {:.3} ms",
            started.elapsed().as_secs_f64() * 1e3
        );
    }
}
