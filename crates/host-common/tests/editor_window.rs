//! The window of third-party plugin editors, with real key events and a real
//! main window. Windows show for a moment.
//!
//! `cargo test -p studio-host-common --test editor_window -- --across-apps`
//! also checks the window of a helper process against the windows of other
//! apps. It brings the Finder to the front, so it does not run by default.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
#[allow(unsafe_code, clippy::unwrap_used, reason = "test")]
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--helper") => macos::helper(args[1].parse().unwrap()),
        Some("--across-apps") => macos::across_apps(),
        // cargo nextest asks for the tests by name, and again for the ignored
        // ones, before it runs any.
        Some("--list") => {
            if !args.iter().any(|arg| arg == "--ignored") {
                println!("editor_window: test");
            }
        }
        _ => macos::run(),
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code, clippy::unwrap_used, reason = "test")]
mod macos {
    use std::process::Command;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent,
        NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSNormalWindowLevel, NSTextField,
        NSView, NSWindow, NSWindowNumberListOptions, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use studio_host_common::{
        EditorWindow, MainWindow, TypedKey, become_accessory_app, follow_main_window,
        listen_to_typing, main_window, pump_events, set_piano_keys,
    };

    const Z: (u16, &str) = (6, "z");
    const X: (u16, &str) = (7, "x");
    const P: (u16, &str) = (35, "p");
    const PLAIN: NSEventModifierFlags = NSEventModifierFlags::empty();

    fn send(window: &NSWindow, kind: NSEventType, key: (u16, &str), flags: NSEventModifierFlags) {
        let text = NSString::from_str(key.1);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind, NSPoint::ZERO, flags, 0.0, window.windowNumber(), None, &text, &text, false, key.0,
        );
        window.sendEvent(&event.unwrap());
    }

    fn main_window_of(mtm: MainThreadMarker) -> Retained<NSWindow> {
        let rect = NSRect::new(NSPoint::new(80.0, 80.0), NSSize::new(200.0, 120.0));
        // SAFETY: the main thread, a valid rect and style, and `Retained`
        // keeps the window.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect,
                NSWindowStyleMask::Titled | NSWindowStyleMask::Miniaturizable,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.orderFrontRegardless();
        window
    }

    fn window_of(editor: &EditorWindow) -> Retained<NSWindow> {
        // SAFETY: the content view of the open window.
        let view = unsafe { &*editor.view_ptr().cast::<NSView>() };
        view.window().unwrap()
    }

    fn typing(editor: &EditorWindow, keys: &Receiver<TypedKey>, mtm: MainThreadMarker) {
        let window = window_of(editor);
        let (down, up) = (NSEventType::KeyDown, NSEventType::KeyUp);
        let heard = || keys.try_iter().collect::<Vec<_>>();
        send(&window, down, Z, PLAIN);
        assert_eq!(heard(), [], "typing to piano is off");
        set_piano_keys("zx");
        send(&window, down, Z, PLAIN);
        send(&window, down, P, PLAIN);
        send(&window, up, P, PLAIN);
        send(&window, up, Z, PLAIN);
        assert_eq!(heard(), [TypedKey::Down('z'), TypedKey::Up('z')]);
        for held in [
            NSEventModifierFlags::Command,
            NSEventModifierFlags::Control,
            NSEventModifierFlags::Option,
        ] {
            send(&window, down, Z, held);
        }
        assert_eq!(heard(), [], "chords");
        // Shift changed the character while the key was down.
        send(&window, down, Z, PLAIN);
        send(&window, up, (Z.0, "Z"), NSEventModifierFlags::Shift);
        assert_eq!(heard(), [TypedKey::Down('z'), TypedKey::Up('z')]);
        // No key up comes while Command is down.
        send(&window, down, X, PLAIN);
        let command = NSEventModifierFlags::Command;
        send(&window, NSEventType::FlagsChanged, (55, ""), command);
        assert_eq!(heard(), [TypedKey::Down('x'), TypedKey::ReleaseAll]);
        send(&window, down, X, PLAIN);
        window.resignKeyWindow();
        assert_eq!(heard(), [TypedKey::Down('x'), TypedKey::ReleaseAll]);

        let field = NSTextField::initWithFrame(
            NSTextField::alloc(mtm),
            NSRect::new(NSPoint::ZERO, NSSize::new(100.0, 24.0)),
        );
        window.contentView().unwrap().addSubview(&field);
        assert!(window.makeFirstResponder(Some(&field)));
        send(&window, down, Z, PLAIN);
        send(&window, up, Z, PLAIN);
        assert_eq!(heard(), [], "the plugin's text field has the keyboard");
        assert_eq!(field.stringValue().to_string(), "z");
        assert!(window.makeFirstResponder(None));
        send(&window, down, Z, PLAIN);
        assert_eq!(heard(), [TypedKey::Down('z')]);
    }

    /// Places of windows from the front, among those of every app.
    fn depth(number: isize, mtm: MainThreadMarker) -> Option<usize> {
        let options = NSWindowNumberListOptions::AllApplications;
        NSWindow::windowNumbersWithOptions(options, mtm)?
            .iter()
            .position(|other| other.integerValue() == number)
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(5), "no {what}");
            pump_events(Duration::from_millis(10));
        }
    }

    /// The main window of one process, and a second one as the helper.
    pub(super) fn across_apps() {
        let mtm = MainThreadMarker::new().unwrap();
        become_accessory_app();
        let main = main_window_of(mtm);
        let mut helper = Command::new(std::env::current_exe().unwrap())
            .args(["--helper", &main.windowNumber().to_string()])
            .spawn()
            .unwrap();
        while helper.try_wait().unwrap().is_none() {
            pump_events(Duration::from_millis(10));
        }
        assert!(helper.wait().unwrap().success());
    }

    pub(super) fn helper(main: isize) {
        let mtm = MainThreadMarker::new().unwrap();
        become_accessory_app();
        let app = |hidden| MainWindow {
            number: main as i64,
            hidden,
        };
        follow_main_window(app(false));
        let editor = EditorWindow::open("Helper", 160, 90).unwrap();
        let window = window_of(&editor);
        until("keyboard", || editor.is_focused());
        assert_eq!(window.level(), NSFloatingWindowLevel);
        Command::new("open")
            .args(["-a", "Finder"])
            .status()
            .unwrap();
        until("normal level", || window.level() == NSNormalWindowLevel);
        until("place above the main window", || {
            let (own, main) = (depth(window.windowNumber(), mtm), depth(main, mtm));
            own.zip(main).is_some_and(|(own, main)| own + 1 == main)
        });
        follow_main_window(app(true));
        until("hiding", || !window.isVisible());
        assert!(!editor.is_closed());
        follow_main_window(app(false));
        until("coming back", || window.isVisible());
        println!("across apps: ok");
    }

    pub(super) fn run() {
        let mtm = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let (typed, keys) = channel();
        listen_to_typing(move |key| typed.send(key).unwrap());
        let main = main_window_of(mtm);
        assert_eq!(main_window().number, main.windowNumber() as i64);

        let first = EditorWindow::open("First", 160, 90).unwrap();
        let second = EditorWindow::open("Second", 160, 90).unwrap();
        for editor in [&first, &second] {
            // A child stays above its parent, and hides and minimizes with
            // it, at the level of every other window.
            let window = window_of(editor);
            assert_eq!(window.parentWindow().as_deref(), Some(&*main));
            assert_eq!(window.level(), main.level());
            assert_eq!(editor.size(), (160, 90));
        }
        typing(&first, &keys, mtm);

        // Hidden is not closed; the close button is, and ends the held key.
        window_of(&first).orderOut(None);
        assert!(!first.is_closed());
        first.focus();
        window_of(&first).performClose(None);
        assert!(first.is_closed() && !second.is_closed());
        assert_eq!(keys.try_iter().collect::<Vec<_>>(), [TypedKey::ReleaseAll]);
        drop((first, second));
        assert!(main.childWindows().is_none_or(|windows| windows.is_empty()));
        assert!(main.isVisible());
        main.close();
        println!("editor window: ok");
    }
}
