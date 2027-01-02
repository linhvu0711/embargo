//! Opens an app behind the one the person uses.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};

/// Starts Embargo with no window.
pub const NO_WINDOW: &str = "--no-window";

/// On a new Mac, macOS sometimes never answers.
const LIMIT: Duration = Duration::from_secs(10);

/// Opens the Embargo that this program is a part of, with no window. `false`
/// when macOS didn't.
pub fn open_app() -> bool {
    app_around().is_some_and(|app| open_behind(&app, &[NO_WINDOW]))
}

fn app_around() -> Option<PathBuf> {
    let program = env::current_exe().ok()?.canonicalize().ok()?;
    let app = program
        .ancestors()
        .find(|folder| folder.extension().is_some_and(|end| end == "app"))?;
    Some(app.into())
}

/// An app that runs already gets no arguments.
pub(crate) fn open_behind(app: &Path, arguments: &[&str]) -> bool {
    autoreleasepool(|_| {
        let app = NSURL::fileURLWithPath(&NSString::from_str(&app.to_string_lossy()));
        let arguments: Vec<_> = arguments
            .iter()
            .map(|argument| NSString::from_str(argument))
            .collect();
        let how = NSWorkspaceOpenConfiguration::configuration();
        how.setActivates(false);
        how.setArguments(&NSArray::from_retained_slice(&arguments));
        let (tell, told) = mpsc::channel();
        let done = RcBlock::new(move |_: *mut NSRunningApplication, error: *mut NSError| {
            // Nobody listens after the limit.
            let _ = tell.send(error.is_null());
        });
        NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
            &app,
            &how,
            Some(&done),
        );
        told.recv_timeout(LIMIT).unwrap_or(false)
    })
}
