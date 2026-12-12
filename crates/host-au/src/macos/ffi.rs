//! Every unsafe call of the Audio Unit host: AudioToolbox, CoreFoundation and
//! the Objective-C calls that build editor views. The rest of the crate uses
//! the safe types here.

use std::ffi::{c_char, c_void};
use std::ptr::{NonNull, null, null_mut};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{NSRect, NSSize};

use super::clock::HostClock;

type OsStatus = i32;
type CfRef = *const c_void;
type AudioComponent = *mut c_void;
type AudioUnitRaw = *mut c_void;
type ListenerRef = *mut c_void;

const NO_ERR: OsStatus = 0;
const SCOPE_GLOBAL: u32 = 0;
const SCOPE_INPUT: u32 = 1;
const SCOPE_OUTPUT: u32 = 2;
const PROPERTY_CLASS_INFO: u32 = 0;
const PROPERTY_PARAMETER_LIST: u32 = 3;
const PROPERTY_PARAMETER_INFO: u32 = 4;
const PROPERTY_STREAM_FORMAT: u32 = 8;
const PROPERTY_LATENCY: u32 = 12;
const PROPERTY_MAX_FRAMES: u32 = 14;
const PROPERTY_PARAMETER_VALUE_STRINGS: u32 = 16;
const PROPERTY_RENDER_CALLBACK: u32 = 23;
const PROPERTY_HOST_CALLBACKS: u32 = 27;
const PROPERTY_COCOA_UI: u32 = 31;
const FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
const FORMAT_FLAGS: u32 = 1 | 8 | (1 << 5); // float, packed, non-interleaved
const BYTES_PER_SAMPLE: u32 = 4;
const TIMESTAMP_SAMPLE_TIME_VALID: u32 = 1;
const CF_STRING_UTF8: u32 = 0x0800_0100;
const CF_PLIST_BINARY: isize = 200;
const PARAM_FLAG_HAS_CF_NAME: u32 = 1 << 27;
const PARAM_NAME_LEN: usize = 52;
const EVENT_VALUE: u32 = 0;
const EVENT_BEGIN: u32 = 1;
const EVENT_END: u32 = 2;
const STEREO: usize = 2;

/// Which component to look for. Zero fields match anything.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Description {
    pub(crate) component_type: u32,
    pub(crate) component_sub_type: u32,
    pub(crate) component_manufacturer: u32,
    pub(crate) component_flags: u32,
    pub(crate) component_flags_mask: u32,
}

#[repr(C)]
struct StreamDescription {
    sample_rate: f64,
    format_id: u32,
    format_flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels_per_frame: u32,
    bits_per_channel: u32,
    reserved: u32,
}

#[repr(C)]
struct AudioBuffer {
    channels: u32,
    byte_size: u32,
    data: *mut c_void,
}

#[repr(C)]
struct AudioBufferList {
    count: u32,
    buffers: [AudioBuffer; 1],
}

#[repr(C)]
struct StereoBufferList {
    count: u32,
    buffers: [AudioBuffer; STEREO],
}

#[repr(C)]
#[derive(Default)]
struct SmpteTime {
    subframes: i16,
    subframe_divisor: i16,
    counter: u32,
    kind: u32,
    flags: u32,
    hours: i16,
    minutes: i16,
    seconds: i16,
    frames: i16,
}

#[repr(C)]
#[derive(Default)]
struct TimeStamp {
    sample_time: f64,
    host_time: u64,
    rate_scalar: f64,
    word_clock_time: u64,
    smpte_time: SmpteTime,
    flags: u32,
    reserved: u32,
}

type RenderProc = unsafe extern "C-unwind" fn(
    *mut c_void,
    *mut u32,
    *const TimeStamp,
    u32,
    u32,
    *mut AudioBufferList,
) -> OsStatus;

#[repr(C)]
struct RenderCallback {
    input_proc: Option<RenderProc>,
    refcon: *mut c_void,
}

#[repr(C)]
struct ParameterInfo {
    name: [c_char; PARAM_NAME_LEN],
    unit_name: CfRef,
    clump_id: u32,
    cf_name: CfRef,
    unit: u32,
    min: f32,
    max: f32,
    default: f32,
    flags: u32,
}

#[repr(C)]
struct CocoaViewInfo {
    bundle_location: CfRef,
    view_class: [CfRef; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AuParameter {
    unit: AudioUnitRaw,
    id: u32,
    scope: u32,
    element: u32,
}

#[repr(C)]
struct AuEvent {
    kind: u32,
    parameter: AuParameter,
}

type EventProc = unsafe extern "C-unwind" fn(*mut c_void, *mut c_void, *const AuEvent, u64, f32);

type BeatAndTempoProc = unsafe extern "C-unwind" fn(*mut c_void, *mut f64, *mut f64) -> OsStatus;
type MusicalTimeProc =
    unsafe extern "C-unwind" fn(*mut c_void, *mut u32, *mut f32, *mut u32, *mut f64) -> OsStatus;
type TransportStateProc = unsafe extern "C-unwind" fn(
    *mut c_void,
    *mut u8,
    *mut u8,
    *mut f64,
    *mut u8,
    *mut f64,
    *mut f64,
) -> OsStatus;
type TransportState2Proc = unsafe extern "C-unwind" fn(
    *mut c_void,
    *mut u8,
    *mut u8,
    *mut u8,
    *mut f64,
    *mut u8,
    *mut f64,
    *mut f64,
) -> OsStatus;

/// `HostCallbackInfo`: how a unit asks the host for tempo and transport.
#[repr(C)]
struct HostCallbackInfo {
    user_data: *mut c_void,
    beat_and_tempo: Option<BeatAndTempoProc>,
    musical_time: Option<MusicalTimeProc>,
    transport_state: Option<TransportStateProc>,
    transport_state2: Option<TransportState2Proc>,
}

/// Writes `value` through `out` unless the unit passed null.
///
/// # Safety
/// `out` is null or valid for one write.
unsafe fn put<T>(out: *mut T, value: T) {
    // SAFETY: the caller promises `out` is null or writable.
    if let Some(out) = unsafe { out.as_mut() } {
        *out = value;
    }
}

/// The clock a callback's user data points at.
///
/// # Safety
/// `user_data` is null or the `HostClock` of a unit that is still open.
unsafe fn clock<'a>(user_data: *mut c_void) -> Option<&'a HostClock> {
    // SAFETY: see above; the clock lives as long as the unit.
    unsafe { user_data.cast::<HostClock>().as_ref() }
}

unsafe extern "C-unwind" fn beat_and_tempo(
    user_data: *mut c_void,
    beat: *mut f64,
    tempo: *mut f64,
) -> OsStatus {
    // SAFETY: `user_data` is the unit's clock and the out pointers come from
    // the unit, null or writable.
    unsafe {
        let Some(clock) = clock(user_data) else {
            return NO_ERR;
        };
        let reading = clock.read();
        put(beat, reading.beat);
        put(tempo, reading.tempo);
    }
    NO_ERR
}

unsafe extern "C-unwind" fn musical_time(
    user_data: *mut c_void,
    to_next_beat: *mut u32,
    numerator: *mut f32,
    denominator: *mut u32,
    bar_start: *mut f64,
) -> OsStatus {
    // SAFETY: as in `beat_and_tempo`.
    unsafe {
        let Some(clock) = clock(user_data) else {
            return NO_ERR;
        };
        let reading = clock.read();
        let (top, bottom) = reading.time_signature();
        put(to_next_beat, reading.frames_to_next_beat());
        put(numerator, top);
        put(denominator, bottom);
        put(bar_start, reading.bar_start_beat());
    }
    NO_ERR
}

/// Answers both transport callbacks; `recording` is null for the first.
///
/// # Safety
/// As in `beat_and_tempo`.
#[allow(clippy::too_many_arguments, reason = "mirrors the C callback")]
unsafe fn transport(
    user_data: *mut c_void,
    playing: *mut u8,
    recording: *mut u8,
    changed: *mut u8,
    sample: *mut f64,
    cycling: *mut u8,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) -> OsStatus {
    // SAFETY: the caller passes the unit's pointers through.
    unsafe {
        let Some(clock) = clock(user_data) else {
            return NO_ERR;
        };
        let reading = clock.read();
        put(playing, u8::from(reading.playing));
        put(recording, 0);
        put(changed, u8::from(clock.take_changed()));
        put(sample, reading.sample_in_timeline());
        put(cycling, 0);
        put(cycle_start, 0.0);
        put(cycle_end, 0.0);
    }
    NO_ERR
}

unsafe extern "C-unwind" fn transport_state(
    user_data: *mut c_void,
    playing: *mut u8,
    changed: *mut u8,
    sample: *mut f64,
    cycling: *mut u8,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) -> OsStatus {
    // SAFETY: the unit's own pointers, passed through.
    unsafe {
        transport(
            user_data,
            playing,
            null_mut(),
            changed,
            sample,
            cycling,
            cycle_start,
            cycle_end,
        )
    }
}

#[allow(clippy::too_many_arguments, reason = "mirrors the C callback")]
unsafe extern "C-unwind" fn transport_state2(
    user_data: *mut c_void,
    playing: *mut u8,
    recording: *mut u8,
    changed: *mut u8,
    sample: *mut f64,
    cycling: *mut u8,
    cycle_start: *mut f64,
    cycle_end: *mut f64,
) -> OsStatus {
    // SAFETY: the unit's own pointers, passed through.
    unsafe {
        transport(
            user_data,
            playing,
            recording,
            changed,
            sample,
            cycling,
            cycle_start,
            cycle_end,
        )
    }
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C-unwind" {
    fn AudioComponentFindNext(after: AudioComponent, desc: *const Description) -> AudioComponent;
    fn AudioComponentCopyName(component: AudioComponent, name: *mut CfRef) -> OsStatus;
    fn AudioComponentGetDescription(component: AudioComponent, desc: *mut Description) -> OsStatus;
    fn AudioComponentGetVersion(component: AudioComponent, version: *mut u32) -> OsStatus;
    fn AudioComponentInstanceNew(component: AudioComponent, out: *mut AudioUnitRaw) -> OsStatus;
    fn AudioComponentInstanceDispose(unit: AudioUnitRaw) -> OsStatus;
    fn AudioUnitInitialize(unit: AudioUnitRaw) -> OsStatus;
    fn AudioUnitUninitialize(unit: AudioUnitRaw) -> OsStatus;
    fn AudioUnitGetPropertyInfo(
        unit: AudioUnitRaw,
        id: u32,
        scope: u32,
        element: u32,
        size: *mut u32,
        writable: *mut u8,
    ) -> OsStatus;
    fn AudioUnitGetProperty(
        unit: AudioUnitRaw,
        id: u32,
        scope: u32,
        element: u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> OsStatus;
    fn AudioUnitSetProperty(
        unit: AudioUnitRaw,
        id: u32,
        scope: u32,
        element: u32,
        data: *const c_void,
        size: u32,
    ) -> OsStatus;
    fn AudioUnitSetParameter(
        unit: AudioUnitRaw,
        id: u32,
        scope: u32,
        element: u32,
        value: f32,
        offset: u32,
    ) -> OsStatus;
    fn AudioUnitRender(
        unit: AudioUnitRaw,
        flags: *mut u32,
        time: *const TimeStamp,
        bus: u32,
        frames: u32,
        data: *mut AudioBufferList,
    ) -> OsStatus;
    fn AudioUnitReset(unit: AudioUnitRaw, scope: u32, element: u32) -> OsStatus;
    fn MusicDeviceMIDIEvent(
        unit: AudioUnitRaw,
        status: u32,
        data1: u32,
        data2: u32,
        offset: u32,
    ) -> OsStatus;
    fn AUEventListenerCreate(
        proc_: EventProc,
        refcon: *mut c_void,
        run_loop: CfRef,
        mode: CfRef,
        interval: f32,
        granularity: f32,
        out: *mut ListenerRef,
    ) -> OsStatus;
    fn AUEventListenerAddEventType(
        listener: ListenerRef,
        object: *mut c_void,
        event: *const AuEvent,
    ) -> OsStatus;
    fn AUListenerDispose(listener: ListenerRef) -> OsStatus;
    fn AUParameterSet(
        sending: ListenerRef,
        object: *mut c_void,
        parameter: *const AuParameter,
        value: f32,
        offset: u32,
    ) -> OsStatus;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: CfRef;
    fn CFRelease(object: CfRef);
    fn CFStringGetCString(string: CfRef, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
    fn CFStringGetLength(string: CfRef) -> isize;
    fn CFArrayGetCount(array: CfRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CfRef, index: isize) -> CfRef;
    fn CFDataCreate(allocator: CfRef, bytes: *const u8, length: isize) -> CfRef;
    fn CFDataGetLength(data: CfRef) -> isize;
    fn CFDataGetBytePtr(data: CfRef) -> *const u8;
    fn CFPropertyListCreateData(
        allocator: CfRef,
        plist: CfRef,
        format: isize,
        options: usize,
        error: *mut CfRef,
    ) -> CfRef;
    fn CFPropertyListCreateWithData(
        allocator: CfRef,
        data: CfRef,
        options: usize,
        format: *mut isize,
        error: *mut CfRef,
    ) -> CfRef;
    fn CFRunLoopGetMain() -> CfRef;
}

#[link(name = "CoreAudioKit", kind = "framework")]
unsafe extern "C" {}

/// Text of a CFString, which is released afterwards when `owned`.
fn cf_string(string: CfRef, owned: bool) -> Option<String> {
    if string.is_null() {
        return None;
    }
    // SAFETY: `string` is a valid CFString for the duration of the call.
    unsafe {
        let length = CFStringGetLength(string).max(0);
        let size = length * 4 + 1;
        let mut buffer = vec![0 as c_char; usize::try_from(size).unwrap_or(1)];
        let ok = CFStringGetCString(string, buffer.as_mut_ptr(), size, CF_STRING_UTF8) != 0;
        if owned {
            CFRelease(string);
        }
        ok.then(|| {
            let bytes: Vec<u8> = buffer
                .iter()
                .take_while(|&&c| c != 0)
                .map(|&c| c as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
}

/// A registered Audio Unit class. Valid for the life of the process.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Component(AudioComponent);

impl Component {
    /// Every component matching `description`.
    pub(crate) fn find_all(description: &Description) -> Vec<Self> {
        let mut found = Vec::new();
        let mut current: AudioComponent = null_mut();
        loop {
            // SAFETY: `current` is null or a component returned by the
            // previous call; `description` outlives the call.
            current = unsafe { AudioComponentFindNext(current, description) };
            if current.is_null() {
                return found;
            }
            found.push(Self(current));
        }
    }

    /// The first component matching `description`.
    pub(crate) fn find(description: &Description) -> Option<Self> {
        // SAFETY: as in `find_all`.
        let found = unsafe { AudioComponentFindNext(null_mut(), description) };
        (!found.is_null()).then_some(Self(found))
    }

    /// The component's codes.
    pub(crate) fn description(self) -> Option<Description> {
        let mut description = Description {
            component_type: 0,
            component_sub_type: 0,
            component_manufacturer: 0,
            component_flags: 0,
            component_flags_mask: 0,
        };
        // SAFETY: `self.0` is a registered component and `description` is
        // writable.
        let status = unsafe { AudioComponentGetDescription(self.0, &mut description) };
        (status == NO_ERR).then_some(description)
    }

    /// "Maker: Name".
    pub(crate) fn name(self) -> Option<String> {
        let mut name: CfRef = null();
        // SAFETY: on success `name` is a CFString we own.
        let status = unsafe { AudioComponentCopyName(self.0, &mut name) };
        if status != NO_ERR {
            return None;
        }
        cf_string(name, true)
    }

    /// Version as "major.minor.bugfix".
    pub(crate) fn version(self) -> String {
        let mut version = 0_u32;
        // SAFETY: `version` is writable.
        let status = unsafe { AudioComponentGetVersion(self.0, &mut version) };
        if status != NO_ERR {
            return String::new();
        }
        format!(
            "{}.{}.{}",
            version >> 16,
            (version >> 8) & 0xFF,
            version & 0xFF
        )
    }
}

/// What a parameter reports about itself.
pub(crate) struct ParamInfo {
    pub(crate) name: String,
    pub(crate) unit: u32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) default: f32,
    pub(crate) flags: u32,
}

/// Input audio handed to an effect while it renders.
pub(crate) struct RenderInput {
    channels: [Vec<f32>; STEREO],
    frames: usize,
}

impl RenderInput {
    /// Room for `max_frames` frames per channel.
    pub(crate) fn new(max_frames: usize) -> Box<Self> {
        Box::new(Self {
            channels: [vec![0.0; max_frames], vec![0.0; max_frames]],
            frames: 0,
        })
    }

    /// Copies the block's input in.
    pub(crate) fn fill(&mut self, inputs: [&[f32]; STEREO], frames: usize) {
        let frames = frames.min(self.channels[0].len());
        for (target, source) in self.channels.iter_mut().zip(inputs) {
            target[..frames].copy_from_slice(&source[..frames]);
        }
        self.frames = frames;
    }
}

unsafe extern "C-unwind" fn render_input(
    refcon: *mut c_void,
    _flags: *mut u32,
    _time: *const TimeStamp,
    _bus: u32,
    frames: u32,
    data: *mut AudioBufferList,
) -> OsStatus {
    // SAFETY: `refcon` is the `RenderInput` the processor owns and keeps
    // alive, at a fixed address, until it removes this callback. `data`
    // points at a buffer list with `count` buffers, as AudioToolbox promises.
    unsafe {
        let Some(input) = refcon.cast::<RenderInput>().as_ref() else {
            return NO_ERR;
        };
        let Some(list) = data.as_mut() else {
            return NO_ERR;
        };
        let count = list.count as usize;
        let buffers = std::slice::from_raw_parts_mut(list.buffers.as_mut_ptr(), count);
        let frames = (frames as usize).min(input.frames);
        for (index, buffer) in buffers.iter_mut().enumerate() {
            let source = &input.channels[index.min(STEREO - 1)];
            let samples = buffer.byte_size as usize / BYTES_PER_SAMPLE as usize;
            if buffer.data.is_null() {
                continue;
            }
            let target = std::slice::from_raw_parts_mut(buffer.data.cast::<f32>(), samples);
            let copied = frames.min(samples);
            target[..copied].copy_from_slice(&source[..copied]);
            target[copied..].fill(0.0);
        }
    }
    NO_ERR
}

/// An open Audio Unit. Disposed when dropped.
pub(crate) struct Unit {
    raw: AudioUnitRaw,
    initialized: bool,
    /// Read by the host callbacks. Boxed so its address stays fixed; dropped
    /// after the unit is disposed.
    clock: Box<HostClock>,
}

// SAFETY: an AudioUnit handle may be used from any thread. The host only
// renders it from the audio thread and changes properties from the UI thread
// while it is not rendering, as Audio Unit hosts do.
unsafe impl Send for Unit {}
// SAFETY: see `Send`.
unsafe impl Sync for Unit {}

/// An `OSStatus` error.
pub(crate) type Status = Result<(), i32>;

fn check(status: OsStatus) -> Status {
    if status == NO_ERR {
        Ok(())
    } else {
        Err(status)
    }
}

impl Unit {
    /// Opens an instance of `component`. Runs plugin code.
    pub(crate) fn open(component: Component) -> Result<Self, i32> {
        let mut raw: AudioUnitRaw = null_mut();
        // SAFETY: `component` is registered and `raw` is writable.
        check(unsafe { AudioComponentInstanceNew(component.0, &mut raw) })?;
        let unit = Self {
            raw,
            initialized: false,
            clock: Box::new(HostClock::new()),
        };
        let callbacks = HostCallbackInfo {
            user_data: (&*unit.clock as *const HostClock).cast_mut().cast(),
            beat_and_tempo: Some(beat_and_tempo),
            musical_time: Some(musical_time),
            transport_state: Some(transport_state),
            transport_state2: Some(transport_state2),
        };
        // Units that take no tempo refuse the property; that is fine.
        if let Err(status) = unit.set(PROPERTY_HOST_CALLBACKS, SCOPE_GLOBAL, 0, &callbacks) {
            tracing::debug!(status, "the Audio Unit takes no host callbacks");
        }
        Ok(unit)
    }

    /// Tempo and transport the unit reads while rendering.
    pub(crate) fn clock(&self) -> &HostClock {
        &self.clock
    }

    fn set<T>(&self, id: u32, scope: u32, element: u32, value: &T) -> Status {
        let size = u32::try_from(size_of::<T>()).unwrap_or(u32::MAX);
        // SAFETY: `value` points at `size` readable bytes.
        check(unsafe {
            AudioUnitSetProperty(
                self.raw,
                id,
                scope,
                element,
                (value as *const T).cast(),
                size,
            )
        })
    }

    fn get<T>(&self, id: u32, scope: u32, element: u32, value: &mut T) -> Status {
        let mut size = u32::try_from(size_of::<T>()).unwrap_or(u32::MAX);
        // SAFETY: `value` points at `size` writable bytes.
        check(unsafe {
            AudioUnitGetProperty(
                self.raw,
                id,
                scope,
                element,
                (value as *mut T).cast(),
                &mut size,
            )
        })
    }

    fn property_size(&self, id: u32, scope: u32, element: u32) -> Option<u32> {
        let mut size = 0_u32;
        // SAFETY: both out pointers are valid or null.
        let status = unsafe {
            AudioUnitGetPropertyInfo(self.raw, id, scope, element, &mut size, null_mut())
        };
        (status == NO_ERR).then_some(size)
    }

    /// Sets non-interleaved stereo float at `sample_rate` on the main output
    /// bus and, when `input`, the main input bus.
    pub(crate) fn set_format(&self, sample_rate: u32, input: bool) -> Status {
        self.clock.set_sample_rate(sample_rate);
        let format = StreamDescription {
            sample_rate: f64::from(sample_rate),
            format_id: FORMAT_LINEAR_PCM,
            format_flags: FORMAT_FLAGS,
            bytes_per_packet: BYTES_PER_SAMPLE,
            frames_per_packet: 1,
            bytes_per_frame: BYTES_PER_SAMPLE,
            channels_per_frame: STEREO as u32,
            bits_per_channel: BYTES_PER_SAMPLE * 8,
            reserved: 0,
        };
        self.set(PROPERTY_STREAM_FORMAT, SCOPE_OUTPUT, 0, &format)?;
        if input {
            self.set(PROPERTY_STREAM_FORMAT, SCOPE_INPUT, 0, &format)?;
        }
        Ok(())
    }

    /// Sets the largest block the unit will be asked to render.
    pub(crate) fn set_max_frames(&self, frames: u32) -> Status {
        self.set(PROPERTY_MAX_FRAMES, SCOPE_GLOBAL, 0, &frames)
    }

    /// Feeds the main input bus from `input` while rendering. The caller
    /// keeps `input` alive and in place until `clear_render_input`.
    pub(crate) fn set_render_input(&self, input: &mut RenderInput) -> Status {
        let callback = RenderCallback {
            input_proc: Some(render_input),
            refcon: (input as *mut RenderInput).cast(),
        };
        self.set(PROPERTY_RENDER_CALLBACK, SCOPE_INPUT, 0, &callback)
    }

    /// Removes the input callback.
    pub(crate) fn clear_render_input(&self) {
        let callback = RenderCallback {
            input_proc: None,
            refcon: null_mut(),
        };
        let _ = self.set(PROPERTY_RENDER_CALLBACK, SCOPE_INPUT, 0, &callback);
    }

    /// Allocates the unit's resources. Formats must be set before.
    pub(crate) fn initialize(&mut self) -> Status {
        // SAFETY: `raw` is open.
        check(unsafe { AudioUnitInitialize(self.raw) })?;
        self.initialized = true;
        Ok(())
    }

    /// Processing delay in seconds.
    pub(crate) fn latency_seconds(&self) -> f64 {
        let mut seconds = 0.0_f64;
        self.get(PROPERTY_LATENCY, SCOPE_GLOBAL, 0, &mut seconds)
            .map_or(0.0, |()| seconds)
    }

    /// Ids of the global parameters.
    pub(crate) fn parameter_ids(&self) -> Vec<u32> {
        let Some(size) = self.property_size(PROPERTY_PARAMETER_LIST, SCOPE_GLOBAL, 0) else {
            return Vec::new();
        };
        let mut ids = vec![0_u32; size as usize / size_of::<u32>()];
        let mut size = size;
        // SAFETY: `ids` has room for `size` bytes.
        let status = unsafe {
            AudioUnitGetProperty(
                self.raw,
                PROPERTY_PARAMETER_LIST,
                SCOPE_GLOBAL,
                0,
                ids.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != NO_ERR {
            return Vec::new();
        }
        ids.truncate(size as usize / size_of::<u32>());
        ids
    }

    /// What parameter `id` reports about itself.
    pub(crate) fn parameter_info(&self, id: u32) -> Option<ParamInfo> {
        // SAFETY: an all-zero `ParameterInfo` is valid: null pointers and
        // zero numbers.
        let mut info: ParameterInfo = unsafe { std::mem::zeroed() };
        self.get(PROPERTY_PARAMETER_INFO, SCOPE_GLOBAL, id, &mut info)
            .ok()?;
        let has_cf_name = info.flags & PARAM_FLAG_HAS_CF_NAME != 0;
        let name = has_cf_name
            .then(|| cf_string(info.cf_name, false))
            .flatten()
            .unwrap_or_else(|| {
                let bytes: Vec<u8> = info
                    .name
                    .iter()
                    .take_while(|&&c| c != 0)
                    .map(|&c| c as u8)
                    .collect();
                String::from_utf8_lossy(&bytes).into_owned()
            });
        Some(ParamInfo {
            name,
            unit: info.unit,
            min: info.min,
            max: info.max,
            default: info.default,
            flags: info.flags,
        })
    }

    /// Names of the values of an indexed parameter.
    pub(crate) fn value_strings(&self, id: u32) -> Option<Vec<String>> {
        let mut array: CfRef = null();
        self.get(
            PROPERTY_PARAMETER_VALUE_STRINGS,
            SCOPE_GLOBAL,
            id,
            &mut array,
        )
        .ok()?;
        if array.is_null() {
            return None;
        }
        // SAFETY: `array` is a CFArray of CFStrings that we own.
        let strings = unsafe {
            let count = CFArrayGetCount(array);
            let strings = (0..count)
                .map(|index| {
                    cf_string(CFArrayGetValueAtIndex(array, index), false).unwrap_or_default()
                })
                .collect();
            CFRelease(array);
            strings
        };
        Some(strings)
    }

    /// Sets a global parameter at `offset` frames into the next render.
    pub(crate) fn set_parameter(&self, id: u32, value: f32, offset: u32) {
        // SAFETY: plain value call on an open unit.
        let _ = unsafe { AudioUnitSetParameter(self.raw, id, SCOPE_GLOBAL, 0, value, offset) };
    }

    /// Sets a parameter and tells editors and listeners other than `sender`.
    pub(crate) fn notify_parameter(&self, sender: Option<&Listener>, id: u32, value: f32) {
        let parameter = AuParameter {
            unit: self.raw,
            id,
            scope: SCOPE_GLOBAL,
            element: 0,
        };
        let sending = sender.map_or(null_mut(), |listener| listener.raw);
        // SAFETY: `parameter` names this open unit.
        let _ = unsafe { AUParameterSet(sending, null_mut(), &parameter, value, 0) };
    }

    /// Saved state, as a binary property list.
    pub(crate) fn class_info(&self) -> Option<Vec<u8>> {
        let mut plist: CfRef = null();
        self.get(PROPERTY_CLASS_INFO, SCOPE_GLOBAL, 0, &mut plist)
            .ok()?;
        if plist.is_null() {
            return None;
        }
        // SAFETY: `plist` is a property list we own; the data is released
        // after copying.
        unsafe {
            let data = CFPropertyListCreateData(null(), plist, CF_PLIST_BINARY, 0, null_mut());
            CFRelease(plist);
            if data.is_null() {
                return None;
            }
            let length = usize::try_from(CFDataGetLength(data)).unwrap_or(0);
            let bytes = std::slice::from_raw_parts(CFDataGetBytePtr(data), length).to_vec();
            CFRelease(data);
            Some(bytes)
        }
    }

    /// Restores state saved by `class_info`.
    pub(crate) fn set_class_info(&self, bytes: &[u8]) -> Status {
        let length = isize::try_from(bytes.len()).map_err(|_| -1)?;
        // SAFETY: `bytes` is readable; created objects are released.
        unsafe {
            let data = CFDataCreate(null(), bytes.as_ptr(), length);
            if data.is_null() {
                return Err(-1);
            }
            let plist = CFPropertyListCreateWithData(null(), data, 0, null_mut(), null_mut());
            CFRelease(data);
            if plist.is_null() {
                return Err(-1);
            }
            let result = self.set(PROPERTY_CLASS_INFO, SCOPE_GLOBAL, 0, &plist);
            CFRelease(plist);
            result
        }
    }

    /// Renders `frames` frames of the main output bus into `outputs`.
    pub(crate) fn render(
        &self,
        outputs: [&mut [f32]; STEREO],
        frames: usize,
        sample_time: f64,
    ) -> Status {
        let frames_u32 = u32::try_from(frames).map_err(|_| -1)?;
        let byte_size = frames_u32 * BYTES_PER_SAMPLE;
        let [left, right] = outputs;
        let mut list = StereoBufferList {
            count: STEREO as u32,
            buffers: [
                AudioBuffer {
                    channels: 1,
                    byte_size,
                    data: left.as_mut_ptr().cast(),
                },
                AudioBuffer {
                    channels: 1,
                    byte_size,
                    data: right.as_mut_ptr().cast(),
                },
            ],
        };
        let time = TimeStamp {
            sample_time,
            flags: TIMESTAMP_SAMPLE_TIME_VALID,
            ..TimeStamp::default()
        };
        let mut flags = 0_u32;
        // SAFETY: the list points at two buffers of `frames` floats, which
        // outlive the call.
        check(unsafe {
            AudioUnitRender(
                self.raw,
                &mut flags,
                &time,
                0,
                frames_u32,
                (&mut list as *mut StereoBufferList).cast(),
            )
        })
    }

    /// Sends a MIDI message for the next render, `offset` frames in.
    pub(crate) fn midi(&self, status: u32, data1: u32, data2: u32, offset: u32) {
        // SAFETY: plain value call on an open unit.
        let _ = unsafe { MusicDeviceMIDIEvent(self.raw, status, data1, data2, offset) };
    }

    /// Clears voices and tails.
    pub(crate) fn reset(&self) {
        // SAFETY: plain value call on an open unit.
        let _ = unsafe { AudioUnitReset(self.raw, SCOPE_GLOBAL, 0) };
    }

    /// The unit's own Cocoa editor view, or Apple's generic view of its
    /// parameters.
    pub(crate) fn editor_view(&self) -> Option<View> {
        self.cocoa_view().or_else(|| self.generic_view())
    }

    fn cocoa_view(&self) -> Option<View> {
        let size = self.property_size(PROPERTY_COCOA_UI, SCOPE_GLOBAL, 0)?;
        if (size as usize) < size_of::<CocoaViewInfo>() {
            return None;
        }
        let mut info = CocoaViewInfo {
            bundle_location: null(),
            view_class: [null()],
        };
        self.get(PROPERTY_COCOA_UI, SCOPE_GLOBAL, 0, &mut info)
            .ok()?;
        // SAFETY: the info holds a CFURL and a CFString we own; both are
        // toll-free bridged to NSURL and NSString. The factory class conforms
        // to AUCocoaUIBase, as the property promises.
        unsafe {
            let bundle: *mut AnyObject = msg_send![class!(NSBundle), bundleWithURL: info.bundle_location.cast::<AnyObject>()];
            let class: *const AnyClass = if bundle.is_null() {
                null()
            } else {
                msg_send![bundle, classNamed: info.view_class[0].cast::<AnyObject>()]
            };
            CFRelease(info.bundle_location);
            CFRelease(info.view_class[0]);
            let class = class.as_ref()?;
            let factory: Option<Retained<AnyObject>> = msg_send![class, new];
            let factory = factory?;
            let size = NSSize::new(0.0, 0.0);
            let view: *mut AnyObject =
                msg_send![&*factory, uiViewForAudioUnit: self.raw, withSize: size];
            View::retain(view)
        }
    }

    fn generic_view(&self) -> Option<View> {
        let class = AnyClass::get(c"AUGenericView")?;
        // SAFETY: AUGenericView's designated initializer takes an AudioUnit.
        unsafe {
            let view: *mut AnyObject = msg_send![class, alloc];
            let view: *mut AnyObject = msg_send![view, initWithAudioUnit: self.raw];
            let view = Retained::from_raw(view)?;
            Some(View(view))
        }
    }
}

impl Drop for Unit {
    fn drop(&mut self) {
        // SAFETY: `raw` is open and not used again.
        unsafe {
            if self.initialized {
                AudioUnitUninitialize(self.raw);
            }
            AudioComponentInstanceDispose(self.raw);
        }
    }
}

/// An editor view of a unit.
pub(crate) struct View(Retained<AnyObject>);

impl View {
    fn retain(view: *mut AnyObject) -> Option<Self> {
        // SAFETY: `view` is null or a live NSView.
        unsafe { Retained::retain(view) }.map(Self)
    }

    /// The view's size in points.
    pub(crate) fn size(&self) -> (u32, u32) {
        // SAFETY: NSView responds to `frame`.
        let frame: NSRect = unsafe { msg_send![&*self.0, frame] };
        (
            frame.size.width.max(1.0) as u32,
            frame.size.height.max(1.0) as u32,
        )
    }

    /// Adds the view to `parent`, a raw NSView pointer.
    pub(crate) fn attach(&self, parent: *mut c_void) -> bool {
        let Some(parent) = NonNull::new(parent.cast::<AnyObject>()) else {
            return false;
        };
        // SAFETY: `parent` is the content view of an open editor window.
        unsafe {
            let parent: &AnyObject = parent.as_ref();
            let _: () = msg_send![parent, addSubview: &*self.0];
        }
        true
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: NSView responds to `removeFromSuperview`.
        let _: () = unsafe { msg_send![&*self.0, removeFromSuperview] };
    }
}

/// Changes and gestures from the unit's editor, queued for the controller.
pub(crate) type ListenerSink = Box<dyn FnMut(u32, f32, ListenerEvent)>;

/// What a listener heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListenerEvent {
    /// A gesture started.
    Begin,
    /// A value changed.
    Value,
    /// A gesture ended.
    End,
}

/// Listens on the main run loop for parameter changes and gestures that the
/// unit's editor posts. Disposed when dropped.
pub(crate) struct Listener {
    raw: ListenerRef,
    _sink: Box<ListenerSink>,
}

unsafe extern "C-unwind" fn listener_event(
    refcon: *mut c_void,
    _object: *mut c_void,
    event: *const AuEvent,
    _host_time: u64,
    value: f32,
) {
    // SAFETY: `refcon` is the boxed sink owned by the `Listener`, which
    // disposes the listener before freeing it. Callbacks come on the main run
    // loop, where the controller lives.
    unsafe {
        let (Some(sink), Some(event)) = (refcon.cast::<ListenerSink>().as_mut(), event.as_ref())
        else {
            return;
        };
        let kind = match event.kind {
            EVENT_BEGIN => ListenerEvent::Begin,
            EVENT_END => ListenerEvent::End,
            _ => ListenerEvent::Value,
        };
        sink(event.parameter.id, value, kind);
    }
}

impl Listener {
    /// Listens to every parameter in `ids` of `unit`.
    pub(crate) fn new(unit: &Unit, ids: &[u32], sink: ListenerSink) -> Option<Self> {
        let mut sink = Box::new(sink);
        let mut raw: ListenerRef = null_mut();
        let refcon: *mut ListenerSink = &mut *sink;
        // SAFETY: the sink box outlives the listener (see `Drop`); the main
        // run loop and the common modes constant are valid for the process.
        let status = unsafe {
            AUEventListenerCreate(
                listener_event,
                refcon.cast(),
                CFRunLoopGetMain(),
                kCFRunLoopCommonModes,
                super::config::LISTENER_INTERVAL,
                0.0,
                &mut raw,
            )
        };
        if status != NO_ERR || raw.is_null() {
            return None;
        }
        let listener = Self { raw, _sink: sink };
        for &id in ids {
            for kind in [EVENT_VALUE, EVENT_BEGIN, EVENT_END] {
                let event = AuEvent {
                    kind,
                    parameter: AuParameter {
                        unit: unit.raw,
                        id,
                        scope: SCOPE_GLOBAL,
                        element: 0,
                    },
                };
                // SAFETY: `event` names a parameter of the open unit.
                let _ = unsafe { AUEventListenerAddEventType(listener.raw, null_mut(), &event) };
            }
        }
        Some(listener)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: `raw` was created by `AUEventListenerCreate`.
        let _ = unsafe { AUListenerDispose(self.raw) };
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]
mod tests {
    use studio_plugin::TransportInfo;

    use super::*;
    use crate::macos::codes::parse_format_id;

    #[test]
    fn units_read_tempo_through_the_host_callbacks() {
        let description = parse_format_id("aufx:dely:appl").expect("valid id");
        let Some(component) = Component::find(&description) else {
            return;
        };
        let unit = Unit::open(component).expect("AUDelay opens");
        unit.set_format(48_000, true).expect("format");
        unit.clock().update(&TransportInfo {
            playing: true,
            tempo: 97.0,
            position_beats: 6.0,
            beats_per_bar: 3,
        });
        // SAFETY: an all-zero `HostCallbackInfo` is null pointers.
        let mut info: HostCallbackInfo = unsafe { std::mem::zeroed() };
        unit.get(PROPERTY_HOST_CALLBACKS, SCOPE_GLOBAL, 0, &mut info)
            .expect("the unit keeps the callbacks");
        let (mut beat, mut tempo) = (0.0_f64, 0.0_f64);
        let proc_ = info.beat_and_tempo.expect("beat and tempo callback");
        // SAFETY: the user data is the open unit's clock.
        unsafe { proc_(info.user_data, &mut beat, &mut tempo) };
        assert_eq!((beat, tempo), (6.0, 97.0));
        let (mut to_next, mut top, mut bottom, mut bar) = (1_u32, 0.0_f32, 0_u32, -1.0_f64);
        let proc_ = info.musical_time.expect("musical time callback");
        // SAFETY: as above.
        unsafe {
            proc_(
                info.user_data,
                &mut to_next,
                &mut top,
                &mut bottom,
                &mut bar,
            )
        };
        assert_eq!((to_next, top, bottom, bar), (0, 3.0, 4, 6.0));
        let mut playing = 0_u8;
        let proc_ = info.transport_state2.expect("transport callback");
        // SAFETY: null out pointers are allowed.
        unsafe {
            proc_(
                info.user_data,
                &mut playing,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        assert_eq!(playing, 1);
    }
}
