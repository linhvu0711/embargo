//! Answers what the rules ask about this Mac.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs};

use embargo_core::{App, NEVER_BLOCKED, Timestamp};
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSDate, NSFileManager, NSString, NSTimeZone};

/// Where a person's apps are.
const FOLDERS: [&str; 4] = [
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
];

/// Where macOS keeps Safari, apart from its other apps.
const SAFARI: &str = "/System/Cryptexes/App/System/Applications";

/// How long the time zone is kept. Under the second between two looks of the
/// engine, so the second look after a change has the new zone.
const ZONE_TIME: Duration = Duration::from_millis(900);

pub struct System;

impl embargo_core::Mac for System {
    fn find_app(&self, text: &str) -> Option<App> {
        let text = text.trim();
        if text.contains('/') {
            return None;
        }
        autoreleasepool(|_| app_at(&by_id(text).or_else(|| by_name(text))?))
    }

    fn offset_at(&self, at: Timestamp) -> i32 {
        autoreleasepool(|_| {
            forget_old_zone();
            let date = NSDate::dateWithTimeIntervalSince1970(at.0 as f64);
            let seconds = NSTimeZone::systemTimeZone().secondsFromGMTForDate(&date);
            seconds as i32
        })
    }
}

/// macOS remembers the first zone it gave, also after the person went to
/// another one. To read it again costs much, and the rules ask many times in
/// one look.
fn forget_old_zone() {
    static FORGOTTEN: Mutex<Option<Instant>> = Mutex::new(None);
    let mut forgotten = FORGOTTEN.lock().unwrap();
    if forgotten.is_none_or(|at| at.elapsed() >= ZONE_TIME) {
        NSTimeZone::resetSystemTimeZone();
        *forgotten = Some(Instant::now());
    }
}

pub(crate) fn by_id(id: &str) -> Option<PathBuf> {
    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
    Some(url.path()?.to_string().into())
}

fn folders() -> impl Iterator<Item = PathBuf> {
    let own = env::home_dir().map(|home| home.join("Applications"));
    FOLDERS.map(PathBuf::from).into_iter().chain(own)
}

/// Every app a person can block, by name. It reads the disk for a while.
pub fn installed_apps() -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for path in folders().chain([SAFARI.into()]).flat_map(|at| apps_in(&at)) {
        let Some(app) = autoreleasepool(|_| app_at(&path)) else {
            continue;
        };
        let never = NEVER_BLOCKED.iter().any(|(id, _)| *id == app.id);
        if !never && apps.iter().all(|known| known.id != app.id) {
            apps.push(app);
        }
    }
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps
}

/// The apps in a folder and in the folders in it, where some makers put
/// theirs.
fn apps_in(folder: &Path) -> Vec<PathBuf> {
    let is_app = |path: &PathBuf| path.extension().is_some_and(|end| end == "app");
    let (mut apps, others): (Vec<_>, Vec<_>) = entries(folder).partition(is_app);
    apps.extend(others.iter().flat_map(|path| entries(path)).filter(is_app));
    apps
}

/// Empty when it is no folder or can't be read.
fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path())
}

fn by_name(name: &str) -> Option<PathBuf> {
    let file = format!("{}.app", name.strip_suffix(".app").unwrap_or(name));
    folders()
        .map(|folder| folder.join(&file))
        .find(|app| app.is_dir())
}

fn app_at(path: &Path) -> Option<App> {
    let path = NSString::from_str(path.to_str()?);
    let id = NSBundle::bundleWithPath(&path)?.bundleIdentifier()?;
    let name = NSFileManager::defaultManager()
        .displayNameAtPath(&path)
        .to_string();
    Some(App {
        id: id.to_string(),
        name: name.strip_suffix(".app").unwrap_or(&name).into(),
    })
}
