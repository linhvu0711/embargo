//! Prints the file that this version of Embargo saves, for
//! `crates/engine/released/<version>.json`. Make it again only until the
//! version is out: from then on, people have files like it.

use std::time::Duration;
use std::{env, fs, process};

use embargo_core::{App, Mac, Request, Timestamp};
use embargo_engine::Engine;

struct OneApp;

impl Mac for OneApp {
    fn find_app(&self, _: &str) -> Option<App> {
        Some(App {
            id: "com.apple.MobileSMS".into(),
            name: "Messages".into(),
        })
    }

    fn offset_at(&self, _: Timestamp) -> i32 {
        0
    }
}

fn main() {
    let folder = env::temp_dir().join(format!("embargo-saved-file-{}", process::id()));
    let engine = Engine::start(&folder, OneApp, "today", |_| {}).unwrap();
    for request in [
        Request::NewList {
            name: "Social".into(),
            apps: vec!["Messages".into()],
            sites: vec!["youtube.com".into()],
        },
        Request::NewScheduled {
            name: "Work".into(),
            list: "Social".into(),
            days: Some("weekdays".into()),
            start: "09:00".into(),
            end: "17:00".into(),
            level: "hard".into(),
        },
        Request::Start {
            list: "Social".into(),
            length: "2h".into(),
            level: "easy".into(),
        },
    ] {
        embargo_engine::ask(&folder, &request, Duration::from_secs(10))
            .unwrap()
            .unwrap();
    }
    drop(engine);
    println!(
        "{}",
        fs::read_to_string(folder.join("embargo.json")).unwrap()
    );
    fs::remove_dir_all(folder).unwrap();
}
