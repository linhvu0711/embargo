//! Answers what the rules ask about this Mac.

use std::env;
use std::path::{Path, PathBuf};

use embargo_core::{App, Timestamp};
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
            // macOS remembers the first zone it gave, also after the person
            // went to another one.
            NSTimeZone::resetSystemTimeZone();
            let date = NSDate::dateWithTimeIntervalSince1970(at.0 as f64);
            let seconds = NSTimeZone::systemTimeZone().secondsFromGMTForDate(&date);
            seconds as i32
        })
    }
}

fn by_id(id: &str) -> Option<PathBuf> {
    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
    Some(url.path()?.to_string().into())
}

fn by_name(name: &str) -> Option<PathBuf> {
    let file = format!("{}.app", name.strip_suffix(".app").unwrap_or(name));
    let own = env::home_dir().map(|home| home.join("Applications"));
    FOLDERS
        .map(PathBuf::from)
        .into_iter()
        .chain(own)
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
