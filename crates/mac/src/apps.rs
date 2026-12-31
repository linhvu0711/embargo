//! Watches the running apps and hides the blocked ones.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use embargo_core::{Blocklist, Why};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

use crate::block_page::BlockPage;
use crate::browsers::{Browser, Hold, Watched};
use crate::windows::{self, Windows};
use crate::{Cover, Event, Place, Rect};

const ROUND: Duration = Duration::from_millis(150);

/// The size of the block screen in the middle of the main screen.
const SCREEN: (f64, f64) = (480.0, 220.0);

pub(crate) type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// What one blocked process has done so far.
struct Blocked {
    was_hidden: bool,
    /// Hidden only until the person answers macOS's question.
    asking: bool,
    /// Its windows are gone, and the block screen told the person why.
    told: Option<Why>,
}

/// The app the block screen names. `time` counts the hidings, so an app that
/// was opened again gets the screen again, also after the person closed it.
#[derive(Clone, PartialEq)]
struct Pick {
    pid: i32,
    time: u64,
    cover: Cover,
}

pub(crate) fn watch(
    list: Blocklist,
    browsers: &'static [Browser],
    page: BlockPage,
    on_event: OnEvent,
) -> io::Result<()> {
    let mut watcher = Watcher {
        list: Arc::new(list),
        browsers,
        page,
        on_event,
        watched: HashMap::new(),
        blocked: HashMap::new(),
        times: 0,
        hidden_last: None,
        shown: None,
    };
    thread::Builder::new().name("apps".into()).spawn(move || {
        loop {
            autoreleasepool(|_| watcher.round());
            thread::sleep(ROUND);
        }
    })?;
    Ok(())
}

struct Watcher {
    list: Arc<Blocklist>,
    browsers: &'static [Browser],
    page: BlockPage,
    on_event: OnEvent,
    watched: HashMap<i32, Arc<Watched>>,
    blocked: HashMap<i32, Blocked>,
    times: u64,
    hidden_last: Option<Pick>,
    shown: Option<Pick>,
}

impl Watcher {
    fn round(&mut self) {
        let mut running = Vec::new();
        let mut watched = HashMap::new();
        for app in NSWorkspace::sharedWorkspace().runningApplications() {
            let Some(id) = app.bundleIdentifier().map(|id| id.to_string()) else {
                continue;
            };
            if self.list.blocks_app(&id) {
                running.push((app, Some(Why::App)));
            } else if let Some(browser) = self.browsers.iter().find(|row| row.bundle_id == id)
                && let Some(tabs) = self.watch_tabs(browser, app.processIdentifier())
            {
                tabs.set_in_front(app.isActive());
                let hold = tabs.hold();
                watched.insert(app.processIdentifier(), tabs);
                match hold {
                    Hold::Free => self.bring_back(&app),
                    Hold::WhileAsking => running.push((app, None)),
                    Hold::Blocked(why) => running.push((app, Some(why))),
                }
            }
        }
        self.watched = watched;
        self.blocked.retain(|pid, _| {
            running
                .iter()
                .any(|(app, _)| app.processIdentifier() == *pid)
        });
        if let Some(pick) = &self.hidden_last
            && !self.blocked.contains_key(&pick.pid)
        {
            self.hidden_last = None;
        }
        if !running.is_empty() {
            let windows = Windows::on_screen();
            for (app, why) in &running {
                self.hide(app, *why, &windows);
            }
        }
        self.show(self.hidden_last.clone());
    }

    /// A thread that can't start now is tried again next round.
    fn watch_tabs(&self, browser: &'static Browser, pid: i32) -> Option<Arc<Watched>> {
        let known = self.watched.get(&pid).cloned();
        known.or_else(|| Watched::start(browser, pid, self.list.clone(), self.page.clone()).ok())
    }

    /// Show a browser again that was hidden while macOS asked about it.
    fn bring_back(&self, app: &NSRunningApplication) {
        let state = self.blocked.get(&app.processIdentifier());
        if state.is_some_and(|state| state.asking) {
            app.unhide();
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }

    /// `why` is `None` while macOS asks about the app.
    fn hide(&mut self, app: &NSRunningApplication, why: Option<Why>, windows: &Windows) {
        let pid = app.processIdentifier();
        // An app that refuses to hide still says it is hidden, so only the
        // windows on screen tell whether it is gone.
        let on_screen = windows.of(pid).next().is_some();
        let hidden = app.isHidden();
        let state = self.blocked.entry(pid).or_insert(Blocked {
            was_hidden: true,
            asking: false,
            told: why,
        });
        state.asking = why.is_none();
        if on_screen || (!hidden && state.was_hidden) {
            state.told = None;
        }
        state.was_hidden = hidden;
        if on_screen || !hidden {
            // The answer is false even when it worked.
            app.hide();
        }
        if on_screen || state.told == why {
            return;
        }
        state.told = why;
        if let Some(why) = why {
            self.times += 1;
            self.hidden_last = Some(Pick {
                pid,
                time: self.times,
                cover: Cover {
                    app: name(app),
                    why,
                    place: Place::Middle(middle()),
                },
            });
        }
    }

    fn show(&mut self, pick: Option<Pick>) {
        if self.shown == pick {
            return;
        }
        (self.on_event)(match &pick {
            Some(pick) => Event::Cover(pick.cover.clone()),
            None => Event::Uncover,
        });
        self.shown = pick;
    }
}

fn name(app: &NSRunningApplication) -> String {
    app.localizedName()
        .map(|name| name.to_string())
        .unwrap_or_default()
}

fn middle() -> Rect {
    let screen = windows::main_screen();
    let (width, height) = SCREEN;
    Rect {
        x: screen.x + (screen.width - width) / 2.0,
        y: screen.y + (screen.height - height) / 2.0,
        width,
        height,
    }
}
