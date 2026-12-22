//! `NSWindow` wrapper for plugin editors.

use std::cell::Cell;
use std::ffi::c_void;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly as _};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEventMask,
    NSFloatingWindowLevel, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSRunLoop, NSSize, NSString,
};

thread_local! {
    /// Whether `become_accessory_app` ran.
    static ACCESSORY_APP: Cell<bool> = const { Cell::new(false) };
}

/// Lets a process without an app run loop show windows, with no Dock icon or
/// menu bar, and brings it to the front. Does nothing off the main thread.
pub fn become_accessory_app() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if !ACCESSORY_APP.replace(true) {
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app.finishLaunching();
    }
    #[allow(deprecated, reason = "its replacement needs macOS 14")]
    app.activateIgnoringOtherApps(true);
}

/// Handles window and run loop events of the main thread for up to `wait` in
/// a process without an app run loop.
pub fn pump_events(wait: Duration) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    objc2::rc::autoreleasepool(|_| {
        let until = NSDate::dateWithTimeIntervalSinceNow(wait.as_secs_f64());
        // SAFETY: a constant string AppKit exports.
        let mode = unsafe { NSDefaultRunLoopMode };
        if !ACCESSORY_APP.get() {
            NSRunLoop::currentRunLoop().runMode_beforeDate(mode, &until);
            return;
        }
        let app = NSApplication::sharedApplication(mtm);
        // Waits for the first event only, then takes what is there.
        while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            mode,
            true,
        ) {
            app.sendEvent(&event);
        }
        app.updateWindows();
    });
}

/// A titled, closable window holding one plugin view. It only lives on the
/// main thread.
pub struct EditorWindow {
    window: Retained<NSWindow>,
}

impl EditorWindow {
    /// Opens a window with a content area of `width` by `height` points.
    /// Returns `None` off the main thread.
    pub fn open(title: &str, width: u32, height: u32) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(f64::from(width), f64::from(height)),
        );
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable;
        // SAFETY: called on the main thread with a valid rect and style.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is kept alive by `Retained`, so AppKit must not
        // release it again when the user closes it.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        window.setLevel(NSFloatingWindowLevel);
        window.center();
        window.makeKeyAndOrderFront(None);
        Some(Self { window })
    }

    /// The content view as a raw `NSView` pointer, for the plugin to attach to.
    pub fn view_ptr(&self) -> *mut c_void {
        self.window
            .contentView()
            .map_or(std::ptr::null_mut(), |view| {
                Retained::as_ptr(&view).cast_mut().cast()
            })
    }

    /// Resizes the content area.
    pub fn set_size(&self, width: u32, height: u32) {
        self.window
            .setContentSize(NSSize::new(f64::from(width), f64::from(height)));
    }

    /// Sets whether the user can resize the window.
    pub fn set_resizable(&self, resizable: bool) {
        let mut style = self.window.styleMask();
        style.set(NSWindowStyleMask::Resizable, resizable);
        self.window.setStyleMask(style);
    }

    /// The content area size in points.
    pub fn size(&self) -> (u32, u32) {
        let rect = self.window.contentRectForFrameRect(self.window.frame());
        (
            rect.size.width.max(0.0) as u32,
            rect.size.height.max(0.0) as u32,
        )
    }

    /// Whether the window is still on screen. False once the user closed it.
    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    /// Brings the window to the front.
    pub fn focus(&self) {
        self.window.makeKeyAndOrderFront(None);
    }
}

impl Drop for EditorWindow {
    fn drop(&mut self) {
        self.window.close();
    }
}
