//! An output backend with made-up devices, for tests. Nothing runs by
//! itself: `pump` plays the part of the audio thread.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::types::{
    Connect, OutputBackend, OutputStream, StreamCallbacks, StreamEvent, StreamFormat,
};
use crate::error::EngineError;
use crate::types::{DeviceInfo, EngineConfig};

struct Device {
    name: String,
    /// The rate the device runs at.
    sample_rate: u32,
    channels: usize,
}

struct Open {
    id: u64,
    device: String,
    channels: usize,
    callbacks: StreamCallbacks,
}

/// A stream the backend was asked to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRecord {
    /// The device it opened on.
    pub device: String,
    /// The rate it opened at.
    pub sample_rate: u32,
    /// The buffer size asked for.
    pub buffer_frames: u32,
}

#[derive(Default)]
struct Host {
    /// The first device is the system default.
    devices: Vec<Device>,
    streams: Vec<Open>,
    opened: Vec<OpenRecord>,
    next_id: u64,
}

/// Made-up devices that tests plug, unplug and run. Clones share them.
#[derive(Clone, Default)]
pub struct FakeBackend {
    host: Arc<Mutex<Host>>,
}

/// Closes its stream when dropped.
struct FakeStream {
    id: u64,
    host: Arc<Mutex<Host>>,
}

fn lock(host: &Mutex<Host>) -> MutexGuard<'_, Host> {
    host.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        let mut host = lock(&self.host);
        let index = host.streams.iter().position(|open| open.id == self.id);
        let closed = index.map(|index| host.streams.remove(index));
        // The callbacks are freed after the lock is let go of.
        drop(host);
        drop(closed);
    }
}

impl FakeBackend {
    /// A backend with stereo devices. The first is the system default.
    pub fn new(devices: &[(&str, u32)]) -> Self {
        let backend = Self::default();
        for (name, sample_rate) in devices {
            backend.plug(name, *sample_rate, 2);
        }
        backend
    }

    /// Adds a device running at `sample_rate`.
    pub fn plug(&self, name: &str, sample_rate: u32, channels: usize) {
        lock(&self.host).devices.push(Device {
            name: name.to_owned(),
            sample_rate,
            channels,
        });
    }

    /// Takes a device away. Streams on it report the loss.
    pub fn unplug(&self, name: &str) {
        lock(&self.host)
            .devices
            .retain(|device| device.name != name);
        self.report(name, StreamEvent::DeviceLost);
    }

    /// Changes the rate a device runs at, as another app or the system's
    /// audio settings would. Streams on it have to be reopened.
    pub fn set_rate(&self, name: &str, sample_rate: u32) {
        for device in &mut lock(&self.host).devices {
            if device.name == name {
                device.sample_rate = sample_rate;
            }
        }
        self.report(name, StreamEvent::FormatChanged);
    }

    /// Makes a device the system default. Streams keep their device.
    pub fn make_default(&self, name: &str) {
        lock(&self.host)
            .devices
            .sort_by_key(|device| device.name != name);
    }

    /// Sends `event` to every stream on a device.
    pub fn report(&self, name: &str, event: StreamEvent) {
        for open in &mut lock(&self.host).streams {
            if open.device == name {
                (open.callbacks.event)(event);
            }
        }
    }

    /// Runs one callback of `frames` frames on every open stream. Returns
    /// what the last one played, or nothing when none is open.
    pub fn pump(&self, frames: usize) -> Vec<f32> {
        let mut out = Vec::new();
        for open in &mut lock(&self.host).streams {
            // Noise the callback has to overwrite.
            out = vec![9.0; frames * open.channels];
            (open.callbacks.render)(&mut out, Instant::now());
        }
        out
    }

    /// Devices with an open stream.
    pub fn playing_on(&self) -> Vec<String> {
        lock(&self.host)
            .streams
            .iter()
            .map(|open| open.device.clone())
            .collect()
    }

    /// Every stream opened so far, oldest first.
    pub fn opened(&self) -> Vec<OpenRecord> {
        lock(&self.host).opened.clone()
    }
}

impl OutputBackend for FakeBackend {
    fn open(
        &self,
        config: &EngineConfig,
        connect: Connect<'_>,
    ) -> Result<OutputStream, EngineError> {
        let mut host = lock(&self.host);
        let device = match config.device_name.as_deref() {
            None => host.devices.first_mut().ok_or(EngineError::NoDevice)?,
            Some(name) => host
                .devices
                .iter_mut()
                .find(|device| device.name == name)
                .ok_or_else(|| EngineError::DeviceNotFound(name.to_owned()))?,
        };
        if !config.follow_device_rate {
            device.sample_rate = config.preferred_sample_rate;
        }
        let format = StreamFormat {
            sample_rate: device.sample_rate,
            channels: device.channels,
            device_name: Some(device.name.clone()),
        };
        let device = device.name.clone();
        host.opened.push(OpenRecord {
            device: device.clone(),
            sample_rate: format.sample_rate,
            buffer_frames: config.buffer_frames,
        });
        let id = host.next_id;
        host.next_id += 1;
        host.streams.push(Open {
            id,
            device,
            channels: format.channels,
            callbacks: connect(&format),
        });
        drop(host);
        Ok(Box::new(FakeStream {
            id,
            host: Arc::clone(&self.host),
        }))
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, EngineError> {
        Ok(lock(&self.host)
            .devices
            .iter()
            .enumerate()
            .map(|(index, device)| DeviceInfo {
                name: device.name.clone(),
                is_default: index == 0,
            })
            .collect())
    }
}
