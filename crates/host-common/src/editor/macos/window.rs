//! The `NSWindow` class of plugin editors. It offers key presses to the
//! typing keyboard before the plugin sees them.

use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol as _};
use objc2::{
    ClassType as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, Message as _,
    ProtocolType as _, define_class, msg_send,
};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSEventModifierFlags, NSEventType, NSResponder, NSText,
    NSTextInputClient, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSNotFound, NSRange, NSRect};

use crate::typing;

#[derive(Default)]
pub(super) struct State {
    closed: Cell<bool>,
}

define_class!(
    // SAFETY: `NSWindow` may be subclassed, and the methods below call the
    // ones they replace.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "FeatherDawPluginWindow"]
    #[ivars = State]
    pub(super) struct Window;

    impl Window {
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            if !self.takes(event) {
                // SAFETY: the signature of the method this replaces.
                unsafe { msg_send![super(self), sendEvent: event] }
            }
        }

        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            typing::release_keys();
            // SAFETY: the signature of the method this replaces.
            unsafe { msg_send![super(self), resignKeyWindow] }
        }

        #[unsafe(method(close))]
        fn close_window(&self) {
            self.ivars().closed.set(true);
            typing::release_keys();
            // SAFETY: the signature of the method this replaces.
            unsafe { msg_send![super(self), close] }
        }
    }
);

/// Modifiers that make a key press something else than a note.
const MODIFIERS: NSEventModifierFlags = NSEventModifierFlags::Command
    .union(NSEventModifierFlags::Control)
    .union(NSEventModifierFlags::Option)
    .union(NSEventModifierFlags::Shift);

impl Window {
    pub(super) fn new(
        mtm: MainThreadMarker,
        content: NSRect,
        style: NSWindowStyleMask,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(State::default());
        // SAFETY: the designated initializer, on the main thread, with a
        // valid rect and style.
        unsafe {
            msg_send![
                super(this),
                initWithContentRect: content,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        }
    }

    pub(super) fn is_closed(&self) -> bool {
        self.ivars().closed.get()
    }

    /// Plays piano keys. True when the plugin must not get the event.
    fn takes(&self, event: &NSEvent) -> bool {
        let kind = event.r#type();
        if kind == NSEventType::KeyDown {
            let plain = event.modifierFlags().intersection(MODIFIERS).is_empty();
            plain
                && !self.edits_text()
                && character(event)
                    .is_some_and(|key| typing::press_key(event.keyCode(), key, event.isARepeat()))
        } else if kind == NSEventType::KeyUp {
            typing::lift_key(event.keyCode())
        } else {
            // macOS sends no key up for a key released while Command is down.
            if kind == NSEventType::FlagsChanged
                && event
                    .modifierFlags()
                    .contains(NSEventModifierFlags::Command)
            {
                typing::release_keys();
            }
            false
        }
    }

    /// Whether a text field of the plugin has the keyboard.
    fn edits_text(&self) -> bool {
        self.firstResponder()
            .is_some_and(|responder| is_text(&responder))
    }
}

/// The lower case character of a key press that has exactly one.
fn character(event: &NSEvent) -> Option<char> {
    let text = event.charactersIgnoringModifiers()?.to_string();
    let mut characters = text.chars();
    let first = characters.next()?;
    characters
        .next()
        .is_none()
        .then(|| first.to_ascii_lowercase())
}

fn is_text(responder: &NSResponder) -> bool {
    if responder.isKindOfClass(NSText::class()) || in_web_view(responder) {
        return true;
    }
    // Frameworks that draw their own fields make their whole view a text
    // input client and report a selection only while a field is edited.
    if !<dyn NSTextInputClient>::protocol().is_some_and(|text| responder.conformsToProtocol(text)) {
        return false;
    }
    // SAFETY: a method every text input client has, with this signature.
    let selected: NSRange = unsafe { msg_send![responder, selectedRange] };
    selected.location != NSNotFound as usize
}

/// A page does not say whether one of its text fields has the keyboard, so
/// all keys stay in it.
fn in_web_view(responder: &NSResponder) -> bool {
    let Some(class) = AnyClass::get(c"WKWebView") else {
        return false;
    };
    let mut view = responder.downcast_ref::<NSView>().map(|view| view.retain());
    while let Some(current) = view {
        if current.isKindOfClass(class) {
            return true;
        }
        // SAFETY: the superview of a live view on the main thread.
        view = unsafe { current.superview() };
    }
    false
}
