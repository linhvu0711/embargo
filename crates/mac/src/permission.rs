//! Asks macOS what Embargo may see in a browser. Nothing else asks it.

use std::collections::BTreeMap;
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2_core_services::{AEDeterminePermissionToAutomateTarget, typeWildCard};
use objc2_foundation::{NSAppleEventDescriptor, NSInteger, NSString, NSUserDefaults};

use crate::apps::processes;
use crate::browsers::Browser;

/// How long macOS gets for an answer that needs no person.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);

/// How many questions about one process may wait for an answer. Each holds a
/// thread, maybe for good.
const WAITING_LIMIT: usize = 5;

/// What the user defaults hold. They give 0 when nothing was kept.
const NOT_ASKED: NSInteger = 0;
const ALLOWED: NSInteger = 1;
const REFUSED: NSInteger = 2;

/// May Embargo see the pages of a browser?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    /// The person hasn't been asked yet.
    NotAsked,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    Says(Permission),
    /// The browser isn't running or isn't ready, or macOS gave no answer in
    /// time.
    Silent {
        /// The last answer macOS gave.
        last: Permission,
    },
}

/// What macOS says, with no question to the person. It takes 5 seconds at
/// most, so call it off the main thread.
pub fn now(browser: &Browser) -> Now {
    told(browser, look(browser))
}

/// Has macOS ask the person, unless it did before, and waits for as long as
/// the person needs. It asks about one browser at a time.
pub fn ask(browser: &Browser) -> Now {
    static ASKING: Mutex<()> = Mutex::new(());
    let pid = match look(browser) {
        Some((pid, Permission::NotAsked)) => pid,
        seen => return told(browser, seen),
    };
    let _one_question = ASKING.lock().unwrap();
    autoreleasepool(|_| macos_says(pid, true));
    now(browser)
}

fn told(browser: &Browser, seen: Option<(i32, Permission)>) -> Now {
    match seen {
        Some((_, says)) => Now::Says(says),
        None => Now::Silent {
            last: kept(browser),
        },
    }
}

/// Asks about each running copy of the browser, and keeps the first answer.
fn look(browser: &Browser) -> Option<(i32, Permission)> {
    autoreleasepool(|_| {
        let asked_at = Instant::now();
        let apps = processes(browser.bundle_id);
        let pids: Vec<i32> = apps.iter().map(|app| app.processIdentifier()).collect();
        let (pid, says) = soonest(&pids, ANSWER_LIMIT, |pid| macos_says(pid, false))?;
        keep(browser, says, asked_at);
        Some((pid, says))
    })
}

/// The first answer about one of these processes. macOS sometimes never
/// answers about an app that just started, so each question has a thread of
/// its own.
fn soonest(
    pids: &[i32],
    limit: Duration,
    ask: impl Fn(i32) -> Option<Permission> + Clone + Send + 'static,
) -> Option<(i32, Permission)> {
    /// The process ID of each question without an answer.
    static WAITING: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    let (tell, answers) = mpsc::channel();
    for &pid in pids {
        let mut waiting = WAITING.lock().unwrap();
        if waiting.iter().filter(|one| **one == pid).count() >= WAITING_LIMIT {
            continue;
        }
        let (tell, ask) = (tell.clone(), ask.clone());
        let asking = thread::Builder::new()
            .name("permission".into())
            .spawn(move || {
                let says = autoreleasepool(|_| ask(pid));
                let mut waiting = WAITING.lock().unwrap();
                if let Some(place) = waiting.iter().position(|one| *one == pid) {
                    waiting.swap_remove(place);
                }
                if let Some(says) = says {
                    // Nobody listens after the limit.
                    let _ = tell.send((pid, says));
                }
            });
        match asking {
            Ok(_) => waiting.push(pid),
            Err(error) => eprintln!("Embargo can't ask macOS about a browser: {error}"),
        }
    }
    drop(tell);
    answers.recv_timeout(limit).ok()
}

/// Nothing when the app isn't running, or isn't ready yet. With `ask`, macOS
/// asks the person if it hasn't yet, and this waits for the answer.
fn macos_says(pid: i32, ask: bool) -> Option<Permission> {
    let app = NSAppleEventDescriptor::descriptorWithProcessIdentifier(pid);
    let any = typeWildCard;
    // SAFETY: the descriptor lives as long as `app`.
    let code = unsafe { AEDeterminePermissionToAutomateTarget(app.aeDesc(), any, any, ask) };
    match code {
        0 => Some(Permission::Allowed),
        -1744 => Some(Permission::NotAsked),
        -1743 => Some(Permission::Refused),
        _ => None,
    }
}

/// Keeps the answer for when the browser is closed, unless a later question
/// already has one.
fn keep(browser: &Browser, says: Permission, asked_at: Instant) {
    /// When the newest answered question about each browser was asked.
    static NEWEST: Mutex<BTreeMap<&str, Instant>> = Mutex::new(BTreeMap::new());
    let mut newest = NEWEST.lock().unwrap();
    if newest
        .get(browser.bundle_id)
        .is_some_and(|at| *at > asked_at)
    {
        return;
    }
    newest.insert(browser.bundle_id, asked_at);
    if kept(browser) != says {
        let number = match says {
            Permission::NotAsked => NOT_ASKED,
            Permission::Allowed => ALLOWED,
            Permission::Refused => REFUSED,
        };
        NSUserDefaults::standardUserDefaults().setInteger_forKey(number, &key(browser));
    }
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn gives_up_on_a_browser_that_macos_says_nothing_about() {
        // Given
        let (end, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let macos = move |pid| {
            if pid == 1 {
                let _ = held.lock().unwrap().recv();
            }
            Some(Permission::Allowed)
        };
        // When
        let silent = soonest(&[1], Duration::ZERO, macos.clone());
        let one_of_two = soonest(&[1, 2], Duration::from_secs(60), macos);
        // Then
        assert_eq!(silent, None);
        assert_eq!(one_of_two, Some((2, Permission::Allowed)));
        drop(end);
    }
}
