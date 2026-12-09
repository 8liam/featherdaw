//! COM objects the host gives to plugins.

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use studio_host_common::ParamSender;
use studio_host_common::config::HOST_NAME;
use studio_plugin::{ParamChange, ParamChangeKind, ParamId};
use vst3::Steinberg::Vst::{
    Event, IAttributeList, IAttributeListTrait, IComponentHandler, IComponentHandlerTrait,
    IEventList, IEventListTrait, IHostApplication, IHostApplicationTrait, IMessage, IMessageTrait,
    IParamValueQueue, IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait, ParamID,
    String128, TChar,
};
use vst3::Steinberg::{
    FIDString, IBStream, IBStreamTrait, IPlugFrame, IPlugFrameTrait, IPlugView, TUID, ViewRect,
    int32, int64, kInvalidArgument, kResultFalse, kResultOk, tresult, uint32,
};
use vst3::{Class, ComWrapper, Interface};

use super::strings::to_utf16;
use crate::params::to_plain;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn same_id(a: *const TUID, b: &vst3::com_scrape_types::Guid) -> bool {
    if a.is_null() {
        return false;
    }
    // SAFETY: the plugin passes a pointer to a 16-byte id.
    let a = unsafe { &*a };
    a.iter().zip(b.iter()).all(|(x, y)| *x as u8 == *y)
}

/// `IHostApplication`: the host's name, and messages for plugins whose
/// processor and controller talk through connection points.
pub(crate) struct HostApplication;

impl Class for HostApplication {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for HostApplication {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        // SAFETY: the plugin passes a writable String128.
        let Some(name) = (unsafe { name.as_mut() }) else {
            return kInvalidArgument;
        };
        to_utf16(HOST_NAME, name);
        kResultOk
    }

    unsafe fn createInstance(
        &self,
        cid: *mut TUID,
        iid: *mut TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        if obj.is_null() {
            return kInvalidArgument;
        }
        let created: Option<*mut c_void> =
            if same_id(cid, &IMessage::IID) && same_id(iid, &IMessage::IID) {
                ComWrapper::new(Message::default())
                    .to_com_ptr::<IMessage>()
                    .map(|ptr| ptr.into_raw().cast())
            } else if same_id(cid, &IAttributeList::IID) && same_id(iid, &IAttributeList::IID) {
                ComWrapper::new(AttributeList::default())
                    .to_com_ptr::<IAttributeList>()
                    .map(|ptr| ptr.into_raw().cast())
            } else {
                None
            };
        // SAFETY: `obj` is writable, checked above.
        unsafe {
            *obj = created.unwrap_or(std::ptr::null_mut());
        }
        if created.is_some() {
            kResultOk
        } else {
            kResultFalse
        }
    }
}

/// One stored attribute value.
enum Attribute {
    Int(i64),
    Float(f64),
    String(Vec<TChar>),
    Binary(Vec<u8>),
}

/// `IAttributeList` backed by a map.
#[derive(Default)]
pub(crate) struct AttributeList {
    values: Mutex<HashMap<CString, Attribute>>,
}

impl Class for AttributeList {
    type Interfaces = (IAttributeList,);
}

fn key(id: FIDString) -> Option<CString> {
    // SAFETY: attribute ids are NUL-terminated strings.
    (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }.to_owned())
}

impl IAttributeListTrait for AttributeList {
    unsafe fn setInt(&self, id: FIDString, value: int64) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        lock(&self.values).insert(key, Attribute::Int(value));
        kResultOk
    }

    unsafe fn getInt(&self, id: FIDString, value: *mut int64) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        match (lock(&self.values).get(&key), value.is_null()) {
            (Some(Attribute::Int(found)), false) => {
                // SAFETY: checked for null.
                unsafe { *value = *found };
                kResultOk
            }
            _ => kResultFalse,
        }
    }

    unsafe fn setFloat(&self, id: FIDString, value: f64) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        lock(&self.values).insert(key, Attribute::Float(value));
        kResultOk
    }

    unsafe fn getFloat(&self, id: FIDString, value: *mut f64) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        match (lock(&self.values).get(&key), value.is_null()) {
            (Some(Attribute::Float(found)), false) => {
                // SAFETY: checked for null.
                unsafe { *value = *found };
                kResultOk
            }
            _ => kResultFalse,
        }
    }

    unsafe fn setString(&self, id: FIDString, string: *const TChar) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        if string.is_null() {
            return kInvalidArgument;
        }
        let mut text = Vec::new();
        // SAFETY: the plugin passes a NUL-terminated UTF-16 string.
        unsafe {
            let mut at = string;
            while *at != 0 {
                text.push(*at);
                at = at.add(1);
            }
        }
        text.push(0);
        lock(&self.values).insert(key, Attribute::String(text));
        kResultOk
    }

    unsafe fn getString(
        &self,
        id: FIDString,
        string: *mut TChar,
        size_in_bytes: uint32,
    ) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        let values = lock(&self.values);
        let Some(Attribute::String(text)) = values.get(&key) else {
            return kResultFalse;
        };
        let room = size_in_bytes as usize / size_of::<TChar>();
        if string.is_null() || room == 0 {
            return kInvalidArgument;
        }
        let count = text.len().min(room);
        // SAFETY: `string` has room for `room` units.
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), string, count);
            *string.add(count - 1) = 0;
        }
        kResultOk
    }

    unsafe fn setBinary(
        &self,
        id: FIDString,
        data: *const c_void,
        size_in_bytes: uint32,
    ) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        let bytes = if data.is_null() {
            Vec::new()
        } else {
            // SAFETY: `data` has `size_in_bytes` readable bytes.
            unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size_in_bytes as usize) }
                .to_vec()
        };
        lock(&self.values).insert(key, Attribute::Binary(bytes));
        kResultOk
    }

    unsafe fn getBinary(
        &self,
        id: FIDString,
        data: *mut *const c_void,
        size_in_bytes: *mut uint32,
    ) -> tresult {
        let Some(key) = key(id) else {
            return kInvalidArgument;
        };
        let values = lock(&self.values);
        let Some(Attribute::Binary(bytes)) = values.get(&key) else {
            return kResultFalse;
        };
        if data.is_null() || size_in_bytes.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: both out pointers were checked. The bytes stay valid while
        // the list is alive and the key is not set again, as the API says.
        unsafe {
            *data = bytes.as_ptr().cast();
            *size_in_bytes = uint32::try_from(bytes.len()).unwrap_or(uint32::MAX);
        }
        kResultOk
    }
}

/// `IMessage` with an id and attributes.
pub(crate) struct Message {
    id: Mutex<CString>,
    attributes: ComWrapper<AttributeList>,
}

impl Default for Message {
    fn default() -> Self {
        Self {
            id: Mutex::new(CString::default()),
            attributes: ComWrapper::new(AttributeList::default()),
        }
    }
}

impl Class for Message {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for Message {
    unsafe fn getMessageID(&self) -> FIDString {
        lock(&self.id).as_ptr()
    }

    unsafe fn setMessageID(&self, id: FIDString) {
        if let Some(id) = key(id) {
            *lock(&self.id) = id;
        }
    }

    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        self.attributes
            .as_com_ref::<IAttributeList>()
            .map_or(std::ptr::null_mut(), |list| list.as_ptr())
    }
}

/// `IBStream` over a byte vector.
#[derive(Default)]
pub(crate) struct MemoryStream {
    data: Mutex<(Vec<u8>, usize)>,
}

impl MemoryStream {
    /// A stream to read `bytes` from.
    pub(crate) fn reading(bytes: &[u8]) -> ComWrapper<Self> {
        ComWrapper::new(Self {
            data: Mutex::new((bytes.to_vec(), 0)),
        })
    }

    /// Everything written so far.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        lock(&self.data).0.clone()
    }

    /// Moves back to the start.
    pub(crate) fn rewind(&self) {
        lock(&self.data).1 = 0;
    }
}

impl Class for MemoryStream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for MemoryStream {
    unsafe fn read(&self, buffer: *mut c_void, num_bytes: int32, num_read: *mut int32) -> tresult {
        let mut data = lock(&self.data);
        let (bytes, position) = &mut *data;
        let wanted = usize::try_from(num_bytes).unwrap_or(0);
        let count = wanted.min(bytes.len().saturating_sub(*position));
        if count > 0 && !buffer.is_null() {
            // SAFETY: `buffer` has room for `num_bytes` bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes[*position..].as_ptr(), buffer.cast(), count);
            }
        }
        *position += count;
        if !num_read.is_null() {
            // SAFETY: checked for null.
            unsafe { *num_read = int32::try_from(count).unwrap_or(0) };
        }
        kResultOk
    }

    unsafe fn write(
        &self,
        buffer: *mut c_void,
        num_bytes: int32,
        num_written: *mut int32,
    ) -> tresult {
        let mut data = lock(&self.data);
        let (bytes, position) = &mut *data;
        let count = usize::try_from(num_bytes).unwrap_or(0);
        if buffer.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: `buffer` has `num_bytes` readable bytes.
        let source = unsafe { std::slice::from_raw_parts(buffer.cast::<u8>(), count) };
        let end = *position + count;
        if bytes.len() < end {
            bytes.resize(end, 0);
        }
        bytes[*position..end].copy_from_slice(source);
        *position = end;
        if !num_written.is_null() {
            // SAFETY: checked for null.
            unsafe { *num_written = num_bytes };
        }
        kResultOk
    }

    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let mut data = lock(&self.data);
        let (bytes, position) = &mut *data;
        let base = match mode {
            0 => 0,
            1 => *position as i64,
            2 => bytes.len() as i64,
            _ => return kInvalidArgument,
        };
        let target = (base + pos).clamp(0, bytes.len() as i64);
        *position = usize::try_from(target).unwrap_or(0);
        if !result.is_null() {
            // SAFETY: checked for null.
            unsafe { *result = target };
        }
        kResultOk
    }

    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        if pos.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: checked for null.
        unsafe { *pos = lock(&self.data).1 as i64 };
        kResultOk
    }
}

/// What the component handler needs to turn edits into plain values.
pub(crate) struct HandlerState {
    /// Step count of every parameter, by id.
    pub(crate) steps: HashMap<u32, i32>,
    /// To the UI.
    pub(crate) ui: ParamSender,
    /// To the processor, normalized.
    pub(crate) processor: rtrb::Producer<(u32, f64)>,
}

/// `IComponentHandler`: edits from the plugin's own editor.
pub(crate) struct ComponentHandler {
    pub(crate) state: Mutex<Option<HandlerState>>,
}

impl Class for ComponentHandler {
    type Interfaces = (IComponentHandler,);
}

impl ComponentHandler {
    fn send(&self, id: ParamID, normalized: Option<f64>, kind: ParamChangeKind) {
        let mut state = lock(&self.state);
        let Some(state) = state.as_mut() else {
            return;
        };
        let steps = state.steps.get(&id).copied().unwrap_or(0);
        if let Some(normalized) = normalized {
            let _ = state.processor.push((id, normalized));
        }
        state.ui.push(ParamChange {
            id: ParamId(id),
            value: normalized.map_or(f64::NAN, |n| to_plain(steps, n)),
            kind,
        });
    }
}

impl IComponentHandlerTrait for ComponentHandler {
    unsafe fn beginEdit(&self, id: ParamID) -> tresult {
        self.send(id, None, ParamChangeKind::Begin);
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value_normalized: f64) -> tresult {
        self.send(id, Some(value_normalized), ParamChangeKind::Value);
        kResultOk
    }

    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        self.send(id, None, ParamChangeKind::End);
        kResultOk
    }

    unsafe fn restartComponent(&self, _flags: int32) -> tresult {
        kResultOk
    }
}

/// `IPlugFrame`: resize requests from an editor view.
#[derive(Default)]
pub(crate) struct PlugFrame {
    /// Packed width and height of the last request; 0 when none.
    requested: AtomicU64,
}

impl PlugFrame {
    /// The size asked for, clearing the request.
    #[cfg(target_os = "macos")]
    pub(crate) fn take_request(&self) -> Option<(u32, u32)> {
        let packed = self.requested.swap(0, Ordering::AcqRel);
        (packed != 0).then_some(((packed >> 32) as u32, packed as u32))
    }
}

impl Class for PlugFrame {
    type Interfaces = (IPlugFrame,);
}

impl IPlugFrameTrait for PlugFrame {
    unsafe fn resizeView(&self, _view: *mut IPlugView, new_size: *mut ViewRect) -> tresult {
        // SAFETY: the view passes a readable rect.
        let Some(rect) = (unsafe { new_size.as_ref() }) else {
            return kInvalidArgument;
        };
        let width = u64::try_from(rect.right - rect.left).unwrap_or(0).max(1);
        let height = u64::try_from(rect.bottom - rect.top).unwrap_or(0).max(1);
        self.requested
            .store((width << 32) | height, Ordering::Release);
        kResultOk
    }
}

/// `IEventList` for one block. Only touched on the audio thread, during
/// `process`.
pub(crate) struct EventList {
    events: UnsafeCell<Vec<Event>>,
}

// SAFETY: the list belongs to one processor and is only used by the thread
// running that processor's `process`, one call at a time.
unsafe impl Sync for EventList {}
// SAFETY: see `Sync`.
unsafe impl Send for EventList {}

impl EventList {
    pub(crate) fn new(capacity: usize) -> ComWrapper<Self> {
        ComWrapper::new(Self {
            events: UnsafeCell::new(Vec::with_capacity(capacity)),
        })
    }

    /// The events. Call only from the processor's thread.
    #[allow(clippy::mut_from_ref, reason = "single-thread use, see `Sync`")]
    pub(crate) fn events(&self) -> &mut Vec<Event> {
        // SAFETY: see `Sync`.
        unsafe { &mut *self.events.get() }
    }
}

impl Class for EventList {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        int32::try_from(self.events().len()).unwrap_or(0)
    }

    unsafe fn getEvent(&self, index: int32, e: *mut Event) -> tresult {
        let events = self.events();
        match (
            usize::try_from(index).ok().and_then(|i| events.get(i)),
            e.is_null(),
        ) {
            (Some(event), false) => {
                // SAFETY: checked for null; `Event` is plain data.
                unsafe { std::ptr::copy_nonoverlapping(event, e, 1) };
                kResultOk
            }
            _ => kInvalidArgument,
        }
    }

    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
        let events = self.events();
        if e.is_null() || events.len() == events.capacity() {
            return kResultFalse;
        }
        // SAFETY: checked for null; `Event` is plain data.
        events.push(unsafe { std::ptr::read(e) });
        kResultOk
    }
}

/// `IParamValueQueue` with a fixed capacity.
pub(crate) struct ValueQueue {
    inner: UnsafeCell<(ParamID, Vec<(int32, f64)>)>,
}

// SAFETY: as `EventList`.
unsafe impl Sync for ValueQueue {}
// SAFETY: as `EventList`.
unsafe impl Send for ValueQueue {}

impl ValueQueue {
    #[allow(clippy::mut_from_ref, reason = "single-thread use, see `Sync`")]
    fn inner(&self) -> &mut (ParamID, Vec<(int32, f64)>) {
        // SAFETY: see `Sync`.
        unsafe { &mut *self.inner.get() }
    }
}

impl Class for ValueQueue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for ValueQueue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.inner().0
    }

    unsafe fn getPointCount(&self) -> int32 {
        int32::try_from(self.inner().1.len()).unwrap_or(0)
    }

    unsafe fn getPoint(&self, index: int32, offset: *mut int32, value: *mut f64) -> tresult {
        let points = &self.inner().1;
        match usize::try_from(index).ok().and_then(|i| points.get(i)) {
            Some(&(at, v)) if !offset.is_null() && !value.is_null() => {
                // SAFETY: checked for null.
                unsafe {
                    *offset = at;
                    *value = v;
                }
                kResultOk
            }
            _ => kInvalidArgument,
        }
    }

    unsafe fn addPoint(&self, offset: int32, value: f64, index: *mut int32) -> tresult {
        let points = &mut self.inner().1;
        if points.len() == points.capacity() {
            return kResultFalse;
        }
        points.push((offset, value));
        if !index.is_null() {
            // SAFETY: checked for null.
            unsafe { *index = int32::try_from(points.len() - 1).unwrap_or(0) };
        }
        kResultOk
    }
}

/// `IParameterChanges` with preallocated queues.
pub(crate) struct ParameterChanges {
    queues: Vec<ComWrapper<ValueQueue>>,
    used: UnsafeCell<usize>,
}

// SAFETY: as `EventList`.
unsafe impl Sync for ParameterChanges {}
// SAFETY: as `EventList`.
unsafe impl Send for ParameterChanges {}

impl ParameterChanges {
    pub(crate) fn new(queues: usize, points: usize) -> ComWrapper<Self> {
        ComWrapper::new(Self {
            queues: (0..queues)
                .map(|_| {
                    ComWrapper::new(ValueQueue {
                        inner: UnsafeCell::new((0, Vec::with_capacity(points))),
                    })
                })
                .collect(),
            used: UnsafeCell::new(0),
        })
    }

    #[allow(clippy::mut_from_ref, reason = "single-thread use, see `Sync`")]
    fn used(&self) -> &mut usize {
        // SAFETY: see `Sync`.
        unsafe { &mut *self.used.get() }
    }

    /// Empties every queue.
    pub(crate) fn clear(&self) {
        for queue in &self.queues[..*self.used()] {
            queue.inner().1.clear();
        }
        *self.used() = 0;
    }

    /// Adds a point for `id`. Dropped when the queues are full.
    pub(crate) fn add(&self, id: u32, offset: i32, value: f64) {
        let used = *self.used();
        let queue = match self.queues[..used].iter().find(|q| q.inner().0 == id) {
            Some(queue) => queue,
            None => {
                let Some(queue) = self.queues.get(used) else {
                    return;
                };
                queue.inner().0 = id;
                *self.used() = used + 1;
                queue
            }
        };
        let points = &mut queue.inner().1;
        if points.len() < points.capacity() {
            points.push((offset, value));
        }
    }
}

impl Class for ParameterChanges {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for ParameterChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        int32::try_from(*self.used()).unwrap_or(0)
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        usize::try_from(index)
            .ok()
            .filter(|&i| i < *self.used())
            .and_then(|i| self.queues[i].as_com_ref::<IParamValueQueue>())
            .map_or(std::ptr::null_mut(), |queue| queue.as_ptr())
    }

    unsafe fn addParameterData(
        &self,
        id: *const ParamID,
        index: *mut int32,
    ) -> *mut IParamValueQueue {
        // SAFETY: the plugin passes a readable id.
        let Some(&id) = (unsafe { id.as_ref() }) else {
            return std::ptr::null_mut();
        };
        let used = *self.used();
        let position = match self.queues[..used].iter().position(|q| q.inner().0 == id) {
            Some(position) => position,
            None if used < self.queues.len() => {
                self.queues[used].inner().0 = id;
                *self.used() = used + 1;
                used
            }
            None => return std::ptr::null_mut(),
        };
        if !index.is_null() {
            // SAFETY: checked for null.
            unsafe { *index = int32::try_from(position).unwrap_or(0) };
        }
        self.queues[position]
            .as_com_ref::<IParamValueQueue>()
            .map_or(std::ptr::null_mut(), |queue| queue.as_ptr())
    }
}

/// A raw interface pointer to a host object, for passing to the plugin.
pub(crate) fn raw<C: Class, I: Interface>(object: &ComWrapper<C>) -> *mut I {
    object
        .as_com_ref::<I>()
        .map_or(std::ptr::null_mut(), |ptr| ptr.as_ptr())
}
