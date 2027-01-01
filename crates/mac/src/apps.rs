//! Watches the running apps and hides the blocked ones.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use embargo_core::{Step, Why, next_step};
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use objc2_foundation::{NSArray, NSString};

use crate::block_page::BlockPage;
use crate::browsers::{Browser, Hold, Watched};
use crate::windows::{self, Windows};
use crate::{Cover, Event, Place, Rect, Shared};

const ROUND: Duration = Duration::from_millis(150);

/// The size of the block screen in the middle of the main screen.
const SCREEN: (f64, f64) = (480.0, 220.0);

pub(crate) type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// What one blocked process has done so far.
struct Blocked {
    was_hidden: bool,
    /// Hidden only until the person answers macOS's question.
    asking: bool,
    on_screen_since: Option<Instant>,
    asked_to_quit: bool,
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

impl Pick {
    /// The same screen, over one more place.
    fn over(mut self, more: Rect) -> Self {
        if let Place::Over(place) = self.cover.place {
            self.cover.place = Place::Over(place.around(more));
        }
        self
    }
}

pub(crate) fn watch(
    held: Shared,
    browsers: &'static [Browser],
    page: BlockPage,
    on_event: OnEvent,
) -> io::Result<()> {
    let mut watcher = Watcher {
        held,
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
    held: Shared,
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
        let held = self.held.lock().unwrap().clone();
        let mut running = Vec::new();
        for id in &held.apps {
            running.extend(processes(id).into_iter().map(|app| (app, Some(Why::App))));
        }
        let mut watched = HashMap::new();
        for browser in self.browsers {
            if held.blocks_app(browser.bundle_id) {
                continue;
            }
            for app in processes(browser.bundle_id) {
                if held.sites.is_empty() {
                    self.bring_back(&app);
                    continue;
                }
                let Some(tabs) = self.watch_tabs(browser, app.processIdentifier()) else {
                    continue;
                };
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
        let mut covered: Option<Pick> = None;
        if !running.is_empty() {
            let windows = Windows::on_screen();
            for (app, why) in &running {
                let Some((why, place)) = self.hide(app, *why, &windows) else {
                    continue;
                };
                // One screen covers them all, under the first one's name.
                covered = Some(match covered.take() {
                    Some(first) => first.over(place),
                    None => self.pick(app, why, Place::Over(place)),
                });
            }
        }
        self.show(covered.or_else(|| self.hidden_last.clone()));
    }

    /// A thread that can't start now is tried again next round.
    fn watch_tabs(&self, browser: &'static Browser, pid: i32) -> Option<Arc<Watched>> {
        let known = self.watched.get(&pid).cloned();
        known.or_else(|| Watched::start(browser, pid, self.held.clone(), self.page.clone()).ok())
    }

    /// Show a browser again that was hidden while macOS asked about it.
    fn bring_back(&self, app: &NSRunningApplication) {
        let state = self.blocked.get(&app.processIdentifier());
        if state.is_some_and(|state| state.asking) {
            app.unhide();
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }

    /// `why` is `None` while macOS asks about the app. Gives the place to
    /// cover when the app stays on screen.
    fn hide(
        &mut self,
        app: &NSRunningApplication,
        why: Option<Why>,
        windows: &Windows,
    ) -> Option<(Why, Rect)> {
        let pid = app.processIdentifier();
        // An app that refuses to hide still says it is hidden, so only the
        // windows on screen tell whether it is gone.
        let place = windows.of(pid).reduce(Rect::around);
        let on_screen = place.is_some();
        let hidden = app.isHidden();
        let state = self.blocked.entry(pid).or_insert(Blocked {
            was_hidden: true,
            asking: false,
            on_screen_since: None,
            asked_to_quit: false,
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
        if let Some(place) = place {
            let since = *state.on_screen_since.get_or_insert_with(Instant::now);
            let why = why?;
            match next_step(since.elapsed(), state.asked_to_quit) {
                Step::Hide => {}
                Step::AskToQuit => {
                    state.asked_to_quit = true;
                    app.terminate();
                }
                Step::Cover => return Some((why, place)),
            }
            return None;
        }
        state.on_screen_since = None;
        state.asked_to_quit = false;
        if state.told != why {
            state.told = why;
            if let Some(why) = why {
                self.times += 1;
                self.hidden_last = Some(self.pick(app, why, Place::Middle(middle())));
            }
        }
        None
    }

    fn pick(&self, app: &NSRunningApplication, why: Why, place: Place) -> Pick {
        Pick {
            pid: app.processIdentifier(),
            time: self.times,
            cover: Cover {
                app: name(app),
                why,
                place,
            },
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

/// The running copies of one app. The list of all running apps is up to a
/// second or more late while the main thread sleeps; this answer isn't.
fn processes(bundle_id: &str) -> Retained<NSArray<NSRunningApplication>> {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_id))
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
