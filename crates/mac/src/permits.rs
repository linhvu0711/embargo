//! What macOS lets Embargo see in each browser.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{NSInteger, NSString, NSUserDefaults};

use crate::apple_events::{Permission, Target, permission_now};
use crate::apps::processes;
use crate::browsers::{ASKING, BROWSERS, Browser, Tabs};
use crate::open::open_behind;
use crate::system::by_id;

/// How long a browser that just started gets until macOS knows it.
const START_LIMIT: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(200);

/// What the user defaults hold. They give 0 when nothing was kept.
const NOT_ASKED: NSInteger = 0;
const ALLOWED: NSInteger = 1;
const REFUSED: NSInteger = 2;

/// Each known browser on this Mac. The answer about a closed one is the last
/// that macOS gave, and `Gone` is for a browser that can't tell its pages.
/// Call it off the main thread: macOS takes its time.
pub fn browsers_here() -> Vec<(&'static Browser, Permission)> {
    let here = BROWSERS.iter().filter(|browser| browser.is_installed());
    let answers = here.map(|browser| {
        let answer = match browser.tabs {
            Tabs::Can { .. } => autoreleasepool(|_| match read(browser) {
                Permission::Gone => kept(browser),
                now => now,
            }),
            Tabs::Cannot => Permission::Gone,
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
    while autoreleasepool(|_| read(browser)) == Permission::Gone {
        if started.elapsed() > START_LIMIT {
            return;
        }
        thread::sleep(PAUSE);
    }
    autoreleasepool(|_| {
        if let Some(app) = processes(bundle_id).firstObject() {
            let _one_question = ASKING.lock().unwrap();
            Target::process(app.processIdentifier()).permission(true);
        }
        read(browser);
    });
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

/// What macOS says now, with no question to the person. Every answer is kept
/// here and under one lock, so the one that stays is the newest.
pub(crate) fn read(browser: &Browser) -> Permission {
    static NEWEST: Mutex<()> = Mutex::new(());
    let _newest = NEWEST.lock().unwrap();
    let now = processes(browser.bundle_id)
        .iter()
        .map(|app| permission_now(app.processIdentifier()))
        .find(|now| *now != Permission::Gone)
        .unwrap_or(Permission::Gone);
    let keep = match now {
        Permission::NotAsked => NOT_ASKED,
        Permission::Allowed => ALLOWED,
        Permission::Refused => REFUSED,
        Permission::Gone => return now,
    };
    if kept(browser) != now {
        NSUserDefaults::standardUserDefaults().setInteger_forKey(keep, &key(browser));
    }
    now
}

fn kept(browser: &Browser) -> Permission {
    match NSUserDefaults::standardUserDefaults().integerForKey(&key(browser)) {
        ALLOWED => Permission::Allowed,
        REFUSED => Permission::Refused,
        _ => Permission::NotAsked,
    }
}

fn key(browser: &Browser) -> Retained<NSString> {
    NSString::from_str(&format!("Permission {}", browser.bundle_id))
}
