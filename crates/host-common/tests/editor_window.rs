//! The window of third-party plugin editors, with real key events and a real
//! main window. Windows show for a moment.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
#[allow(unsafe_code, clippy::unwrap_used, reason = "test")]
fn main() {
    macos::run();
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code, clippy::unwrap_used, reason = "test")]
mod macos {
    use std::sync::mpsc::{Receiver, channel};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEvent,
        NSEventModifierFlags, NSEventType, NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use studio_host_common::{
        EditorWindow, TypedKey, listen_to_typing, main_window, set_piano_keys,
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
