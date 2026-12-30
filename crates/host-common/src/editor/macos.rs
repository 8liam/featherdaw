//! `NSWindow` wrapper for plugin editors.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEventMask, NSFloatingWindowLevel,
    NSNormalWindowLevel, NSRunningApplication, NSWindow, NSWindowOrderingMode, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSRunLoop, NSSize, NSString,
};

use super::MainWindow;
use window::Window;

mod window;

thread_local! {
    /// Whether `become_accessory_app` ran.
    static ACCESSORY_APP: Cell<bool> = const { Cell::new(false) };
    /// Editor windows of this process that are open.
    static OPEN: RefCell<Vec<Retained<Window>>> = const { RefCell::new(Vec::new()) };
    /// The app's main window, in a helper process.
    static MAIN: Cell<MainWindow> = const { Cell::new(MainWindow { number: 0, hidden: false }) };
    /// How the editor windows of a helper process are ordered now.
    static STACKING: Cell<Stacking> = const { Cell::new(Stacking::Floating) };
}

/// Where the editor windows of a helper process are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stacking {
    /// Above everything, while the app is in front.
    Floating,
    /// Right above the app's main window, which other apps may cover.
    WithMain,
    /// Not on the screen, as the main window.
    Hidden,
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
        restack(mtm);
    });
}

/// The window of this process that editors belong to.
fn owner(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    let app = NSApplication::sharedApplication(mtm);
    let owns = |window: &NSWindow| {
        window.canBecomeMainWindow() && window.downcast_ref::<Window>().is_none()
    };
    app.mainWindow().filter(|window| owns(window)).or_else(|| {
        app.windows()
            .iter()
            .find(|window| owns(window) && (window.isVisible() || window.isMiniaturized()))
    })
}

/// The app's main window, for helper processes. Empty off the main thread.
pub fn main_window() -> MainWindow {
    let Some(mtm) = MainThreadMarker::new() else {
        return MainWindow::default();
    };
    objc2::rc::autoreleasepool(|_| {
        let hidden = NSApplication::sharedApplication(mtm).isHidden();
        owner(mtm).map_or(MainWindow { number: 0, hidden }, |window| MainWindow {
            number: window.windowNumber() as i64,
            hidden: hidden || window.isMiniaturized(),
        })
    })
}

/// Tells a helper process about the app's main window. Its editor windows
/// follow on the next `pump_events`.
pub fn follow_main_window(main: MainWindow) {
    MAIN.set(main);
}

/// Whether the app, or another helper process of it, is in front.
fn app_in_front() -> bool {
    let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return false;
    };
    let own = NSRunningApplication::currentApplication();
    front == own
        || u32::try_from(front.processIdentifier())
            .is_ok_and(|id| id == std::os::unix::process::parent_id())
        || front
            .executableURL()
            .is_some_and(|url| own.executableURL().is_some_and(|own| own == url))
}

/// Orders the editor windows of a helper process with the app's main window.
/// A window of another process cannot be a child of it.
fn restack(_: MainThreadMarker) {
    let open = OPEN.with_borrow(Clone::clone);
    if open.is_empty() {
        STACKING.set(Stacking::Floating);
        return;
    }
    let main = MAIN.get();
    let wanted = if main.hidden {
        Stacking::Hidden
    } else if app_in_front() {
        Stacking::Floating
    } else {
        Stacking::WithMain
    };
    if STACKING.replace(wanted) == wanted {
        return;
    }
    for window in open {
        match wanted {
            Stacking::Floating => {
                window.setLevel(NSFloatingWindowLevel);
                window.orderFrontRegardless();
            }
            Stacking::WithMain => {
                window.setLevel(NSNormalWindowLevel);
                window.orderWindow_relativeTo(NSWindowOrderingMode::Above, main.number as isize);
            }
            Stacking::Hidden => window.orderOut(None),
        }
    }
}

/// A titled, closable window holding one plugin view. It only lives on the
/// main thread.
pub struct EditorWindow {
    window: Retained<Window>,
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
        // Without a minimize button: it goes away with the main window.
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        let window = Window::new(mtm, rect, style);
        // SAFETY: the window is kept alive by `Retained`, so AppKit must not
        // release it again when the user closes it.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        window.center();
        if ACCESSORY_APP.get() {
            window.setLevel(NSFloatingWindowLevel);
        } else if let Some(owner) = owner(mtm) {
            // SAFETY: both windows are live, and the editor has no children,
            // so this makes no cycle.
            unsafe { owner.addChildWindow_ordered(&window, NSWindowOrderingMode::Above) };
        }
        OPEN.with_borrow_mut(|open| open.push(window.clone()));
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

    /// Whether the user closed the window. One hidden with the app is open.
    pub fn is_closed(&self) -> bool {
        self.window.is_closed()
    }

    /// Whether the window has the keyboard.
    pub fn is_focused(&self) -> bool {
        self.window.isKeyWindow()
    }

    /// Brings the window to the front.
    pub fn focus(&self) {
        self.window.makeKeyAndOrderFront(None);
    }
}

impl Drop for EditorWindow {
    fn drop(&mut self) {
        OPEN.with_borrow_mut(|open| open.retain(|window| !std::ptr::eq(&**window, &*self.window)));
        if let Some(parent) = self.window.parentWindow() {
            parent.removeChildWindow(&self.window);
        }
        self.window.close();
    }
}
