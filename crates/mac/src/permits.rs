//! The browsers on this Mac, for a person to allow.

use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;

use crate::apps::processes;
use crate::browsers::{BROWSERS, Browser, Tabs};
use crate::open::open_behind;
use crate::permission::{self, Now, Permission};
use crate::system::by_id;

/// How long a browser that just started gets until macOS knows it.
const START_LIMIT: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(200);

/// Each known browser on this Mac, and the last that macOS said about it.
/// Nothing for a browser that can't tell its pages. Call it off the main
/// thread: macOS takes its time.
pub fn browsers_here() -> Vec<(&'static Browser, Option<Permission>)> {
    let here = BROWSERS.iter().filter(|browser| browser.is_installed());
    let answers = here.map(|browser| {
        let answer = match browser.tabs {
            Tabs::Can { .. } => match permission::now(browser) {
                Now::Says(says) | Now::Silent { last: says } => Some(says),
            },
            Tabs::Cannot => None,
        };
        (browser, answer)
    });
    answers.collect()
}

/// Has macOS ask the person about this browser, and waits for the answer.
pub fn allow(bundle_id: &str) {
    let Some(browser) = BROWSERS.iter().find(|row| row.bundle_id == bundle_id) else {
        return;
    };
    open_browser(bundle_id);
    let started = Instant::now();
    while let Now::Silent { .. } = permission::ask(browser) {
        if started.elapsed() > START_LIMIT {
            return;
        }
        thread::sleep(PAUSE);
    }
}

/// Starts the browser behind the other apps, unless it runs.
pub fn open_browser(bundle_id: &str) {
    autoreleasepool(|_| {
        if processes(bundle_id).is_empty()
            && let Some(app) = by_id(bundle_id)
        {
            open_behind(&app, &[]);
        }
    });
}
