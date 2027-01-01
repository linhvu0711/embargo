//! Brings Embargo in front of the other apps.

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

/// For a window that a person asked for. Call it on the main thread.
pub fn come_to_front() {
    let main = MainThreadMarker::new().expect("windows are opened on the main thread");
    // macOS turns `activate` down for an app with no Dock icon.
    #[expect(deprecated)]
    NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
}
