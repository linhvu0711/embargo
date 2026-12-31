//! An app that behaves badly on purpose, to see what Embargo does about it.
//! `scripts/fake-app.sh` builds it with one of these modes:
//!
//! - `slow` takes 5 seconds to say which page is open.
//! - `stuck` says YouTube is open and refuses to change the page.
//! - `stubborn` can't be hidden and says no when it is asked to quit.

use std::cell::Cell;

use block2::RcBlock;
use embargo_mac::apple_events::Code;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSBackingStoreType,
    NSTextField, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSObject, NSObjectProtocol,
    NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSTimer,
};

const SLOW: f64 = 5.0;

struct Parts {
    mode: &'static str,
    window: Retained<NSWindow>,
    label: Retained<NSTextField>,
    asked: Cell<u32>,
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct FakeApp;

    // SAFETY: the protocol asks nothing more.
    unsafe impl NSObjectProtocol for FakeApp {}

    // SAFETY: the method has the protocol's signature.
    unsafe impl NSApplicationDelegate for FakeApp {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            self.ivars().window.makeKeyAndOrderFront(None);
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            if self.ivars().mode == "stubborn" {
                NSApplicationTerminateReply::TerminateCancel
            } else {
                NSApplicationTerminateReply::TerminateNow
            }
        }
    }

    impl FakeApp {
        #[unsafe(method(tellPages:reply:))]
        fn tell_pages(&self, _: &NSAppleEventDescriptor, reply: &NSAppleEventDescriptor) {
            let asked = self.ivars().asked.get() + 1;
            self.ivars().asked.set(asked);
            let label = NSString::from_str(&format!("Asked {asked} times"));
            self.ivars().label.setStringValue(&label);

            let page = match self.ivars().mode {
                "stuck" => "https://www.youtube.com/",
                _ => "https://example.com/",
            };
            let page = NSAppleEventDescriptor::descriptorWithString(&NSString::from_str(page));
            reply.setParamDescriptor_forKeyword(&page, number(*b"----"));
            if self.ivars().mode == "slow" {
                answer_later();
            }
        }

        #[unsafe(method(refuse:reply:))]
        fn refuse(&self, _: &NSAppleEventDescriptor, reply: &NSAppleEventDescriptor) {
            const NOT_POSSIBLE: i32 = -10000;
            let error = NSAppleEventDescriptor::descriptorWithInt32(NOT_POSSIBLE);
            reply.setParamDescriptor_forKeyword(&error, number(*b"errn"));
        }
    }
);

/// The reply goes out only after a while, and the app stays usable meanwhile.
fn answer_later() {
    let events = NSAppleEventManager::sharedAppleEventManager();
    let held = events.suspendCurrentAppleEvent();
    let send = RcBlock::new(move |_| {
        // SAFETY: `held` names the event held above, and is used once.
        unsafe { events.resumeWithSuspensionID(held) };
    });
    // SAFETY: the timer runs the block on this same thread.
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(SLOW, false, &send) };
}

impl FakeApp {
    fn new(mode: &'static str, main: MainThreadMarker) -> Retained<Self> {
        let place = NSRect::new(NSPoint::new(120.0, 160.0), NSSize::new(420.0, 240.0));
        // SAFETY: the window isn't released when it closes, see below.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                place,
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: `window` keeps it alive.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setCanHide(mode != "stubborn");
        window.setTitle(&NSProcessInfo::processInfo().processName());
        let label = NSTextField::labelWithString(&NSString::from_str("Asked 0 times"), main);
        label.setFrame(NSRect::new(
            NSPoint::new(24.0, 100.0),
            NSSize::new(300.0, 24.0),
        ));
        if let Some(content) = window.contentView() {
            content.addSubview(&label);
        }
        let this = Self::alloc(main).set_ivars(Parts {
            mode,
            window,
            label,
            asked: Cell::new(0),
        });
        // SAFETY: NSObject's own init.
        unsafe { msg_send![super(this), init] }
    }
}

fn number(code: Code) -> u32 {
    u32::from_be_bytes(code)
}

fn main() {
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    // An app that `open` starts gets no arguments, so the build sets the mode.
    let mode = option_env!("FAKE_APP_MODE").unwrap_or("slow");
    let fake = FakeApp::new(mode, main);
    let events = NSAppleEventManager::sharedAppleEventManager();
    for (selector, id) in [
        (sel!(tellPages:reply:), *b"getd"),
        (sel!(refuse:reply:), *b"setd"),
    ] {
        // SAFETY: both methods take the event and the reply, and `fake` lives
        // until the app ends.
        unsafe {
            events.setEventHandler_andSelector_forEventClass_andEventID(
                &fake,
                selector,
                number(*b"core"),
                number(id),
            );
        }
    }
    let app = NSApplication::sharedApplication(main);
    app.setDelegate(Some(ProtocolObject::from_ref(&*fake)));
    app.run();
}
