//! The system calls the standard library does not wrap.

use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr::NonNull;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

/// A shared read and write mapping, unmapped on drop.
pub(super) struct Mapping {
    base: NonNull<u8>,
    length: usize,
}

// SAFETY: the mapping is plain memory owned by this value. Users keep to the
// access rules of `shared.rs`.
unsafe impl Send for Mapping {}
// SAFETY: as above.
unsafe impl Sync for Mapping {}

impl Mapping {
    /// Creates zeroed shared memory called `name`, readable by this user only.
    pub(super) fn create(name: &str, length: usize) -> io::Result<Self> {
        let memory = open_memory(name, libc::O_RDWR | libc::O_CREAT | libc::O_EXCL)?;
        let sized = memory
            .set_len(length as u64)
            .and_then(|()| Self::map(&memory, length));
        if sized.is_err() {
            unlink_memory(name);
        }
        sized
    }

    /// Maps the memory another process created. Fails when it is too small.
    pub(super) fn open(name: &str, length: usize) -> io::Result<Self> {
        let memory = open_memory(name, libc::O_RDWR)?;
        if memory.metadata()?.len() < length as u64 {
            return Err(io::Error::other("the shared memory is too small"));
        }
        Self::map(&memory, length)
    }

    fn map(memory: &File, length: usize) -> io::Result<Self> {
        // SAFETY: a new mapping of an open file at an address the system picks.
        let base = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                memory.as_raw_fd(),
                0,
            )
        };
        if base == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let base: NonNull<u8> =
            NonNull::new(base.cast()).ok_or_else(|| io::Error::other("mapped at zero"))?;
        // Best effort: a page fault on an audio thread is a late block.
        // SAFETY: the mapping made above.
        unsafe { libc::mlock(base.as_ptr().cast(), length) };
        Ok(Self { base, length })
    }

    pub(super) fn base(&self) -> *mut u8 {
        self.base.as_ptr()
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `map`, unmapped once.
        unsafe { libc::munmap(self.base.as_ptr().cast(), self.length) };
    }
}

fn open_memory(name: &str, flags: libc::c_int) -> io::Result<File> {
    let name = CString::new(name)?;
    let mode: libc::c_uint = 0o600;
    // SAFETY: a valid name, flags and mode.
    let fd = unsafe { libc::shm_open(name.as_ptr(), flags, mode) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` is open and owned by nobody else.
    Ok(unsafe { File::from_raw_fd(fd) })
}

/// Removes the name of shared memory. Mappings stay valid.
pub(super) fn unlink_memory(name: &str) {
    if let Ok(name) = CString::new(name) {
        // SAFETY: a valid name.
        unsafe { libc::shm_unlink(name.as_ptr()) };
    }
}

/// Takes the control channel the app passed as standard input, and points that
/// at nothing and standard output at standard error, so a plugin that reads or
/// prints cannot disturb the channel or the app's output.
pub(super) fn take_channel() -> io::Result<OwnedFd> {
    use std::os::fd::AsFd as _;
    let input = io::stdin().as_fd().try_clone_to_owned()?;
    let null = File::open("/dev/null")?;
    // SAFETY: every descriptor is open; the standard ones are not owned by
    // any Rust value.
    let moved = unsafe {
        libc::dup2(null.as_raw_fd(), libc::STDIN_FILENO) >= 0
            && libc::dup2(libc::STDERR_FILENO, libc::STDOUT_FILENO) >= 0
    };
    if moved {
        Ok(input)
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(target_os = "macos")]
mod futex {
    //! The calls `libc++` and the Rust standard library wait with. The public
    //! `os_sync_wait_on_address` needs macOS 14.4.

    /// Compare a 32-bit word in memory shared between processes.
    pub(super) const COMPARE_AND_WAIT_SHARED: u32 = 3;
    /// Return errors as negative numbers instead of setting `errno`.
    pub(super) const NO_ERRNO: u32 = 0x0100_0000;

    unsafe extern "C" {
        pub(super) fn __ulock_wait(
            operation: u32,
            address: *mut libc::c_void,
            value: u64,
            timeout_us: u32,
        ) -> libc::c_int;
        pub(super) fn __ulock_wake(
            operation: u32,
            address: *mut libc::c_void,
            value: u64,
        ) -> libc::c_int;
    }
}

/// Sleeps while `word`, in shared memory, holds `seen`, for up to `timeout`.
/// May return early.
#[cfg(target_os = "macos")]
pub(super) fn wait(word: &AtomicU32, seen: u32, timeout: Duration) {
    // Zero would wait forever.
    let timeout = u32::try_from(timeout.as_micros())
        .unwrap_or(u32::MAX)
        .max(1);
    // SAFETY: a valid, aligned word for the whole call.
    unsafe {
        futex::__ulock_wait(
            futex::COMPARE_AND_WAIT_SHARED | futex::NO_ERRNO,
            word.as_ptr().cast(),
            u64::from(seen),
            timeout,
        );
    }
}

/// Wakes the thread that sleeps on `word`, in this or another process.
#[cfg(target_os = "macos")]
pub(super) fn wake(word: &AtomicU32) {
    // SAFETY: a valid, aligned word.
    unsafe {
        futex::__ulock_wake(
            futex::COMPARE_AND_WAIT_SHARED | futex::NO_ERRNO,
            word.as_ptr().cast(),
            0,
        );
    }
}

/// Sleeps while `word`, in shared memory, holds `seen`, for up to `timeout`.
/// May return early.
#[cfg(not(target_os = "macos"))]
pub(super) fn wait(word: &AtomicU32, seen: u32, timeout: Duration) {
    // SAFETY: all zeroes is a valid `timespec`.
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    time.tv_sec = timeout.as_secs() as libc::time_t;
    time.tv_nsec = timeout.subsec_nanos() as _;
    // SAFETY: a valid, aligned word and timeout for the whole call.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            word.as_ptr(),
            libc::FUTEX_WAIT,
            seen,
            std::ptr::from_ref(&time),
        );
    }
}

/// Wakes the thread that sleeps on `word`, in this or another process.
#[cfg(not(target_os = "macos"))]
pub(super) fn wake(word: &AtomicU32) {
    // SAFETY: a valid, aligned word.
    unsafe {
        libc::syscall(libc::SYS_futex, word.as_ptr(), libc::FUTEX_WAKE, 1);
    }
}

/// Asks for realtime scheduling of the calling thread, which renders one
/// block every `period_ns`. Without the right to it the thread runs as before.
#[cfg(target_os = "macos")]
#[allow(deprecated, reason = "libc points at another crate for two calls")]
pub fn request_realtime(period_ns: u64) {
    let mut timebase = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: a valid out pointer.
    if unsafe { libc::mach_timebase_info(&mut timebase) } != 0 || timebase.numer == 0 {
        return;
    }
    let ticks = |ns: u64| {
        u32::try_from(ns * u64::from(timebase.denom) / u64::from(timebase.numer))
            .unwrap_or(u32::MAX)
    };
    let mut policy = libc::thread_time_constraint_policy {
        period: ticks(period_ns),
        computation: ticks(period_ns / 2),
        constraint: ticks(period_ns),
        preemptible: 1,
    };
    let count = (size_of_val(&policy) / size_of::<libc::integer_t>()) as u32;
    // SAFETY: the policy struct and its size in integers, for this thread.
    unsafe {
        libc::thread_policy_set(
            libc::pthread_mach_thread_np(libc::pthread_self()),
            libc::THREAD_TIME_CONSTRAINT_POLICY as libc::thread_policy_flavor_t,
            std::ptr::from_mut(&mut policy).cast(),
            count,
        );
    }
}

/// Asks for realtime scheduling of the calling thread. Without the right to
/// it the thread runs as before.
#[cfg(not(target_os = "macos"))]
pub fn request_realtime(_period_ns: u64) {
    // SAFETY: a valid parameter struct, for this thread.
    unsafe {
        let mut param: libc::sched_param = std::mem::zeroed();
        param.sched_priority = libc::sched_get_priority_min(libc::SCHED_FIFO);
        libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &param);
    }
}

/// Ends the process without running exit handlers, which a hung plugin may
/// have installed.
pub(super) fn exit_now() -> ! {
    // SAFETY: always sound; it does not return.
    unsafe { libc::_exit(0) }
}
