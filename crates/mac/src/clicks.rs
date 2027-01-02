//! Clicks of the left button beside a panel of Embargo.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventMask, NSNormalWindowLevel};

/// Calls `f` after each click in another app or in a window of Embargo, from
/// now on. Embargo's panels stand above its windows, and a click on one is not
/// beside it. Call it on the main thread, which also calls `f`.
pub fn on_click_beside(f: fn()) {
    let main = MainThreadMarker::new().expect("the screens are made on the main thread");
    let elsewhere = RcBlock::new(move |_: NonNull<NSEvent>| f());
    NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &elsewhere);
    let here = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: macOS keeps the event until the block returns.
        let window = unsafe { event.as_ref() }.window(main);
        if window.is_some_and(|window| window.level() == NSNormalWindowLevel) {
            f();
        }
        event.as_ptr()
    });
    // SAFETY: the block gives back the event it got.
    unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &here);
    }
}
