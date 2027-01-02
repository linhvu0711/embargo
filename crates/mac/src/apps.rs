//! Watches the running apps and hides the blocked ones.

use std::collections::HashMap;
use std::io;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use embargo_core::{Step, Why, next_step};
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
    NSWorkspaceDidUnhideApplicationNotification, NSWorkspaceWillLaunchApplicationNotification,
};
use objc2_foundation::{NSArray, NSNotification, NSString};

use crate::block_page::BlockPage;
use crate::browsers::{Browser, Hold, Watched};
use crate::displays::{display_of, display_with_pointer};
use crate::wake::Wake;
use crate::windows::Windows;
use crate::{Cover, Event, Opened, Place, Rect, Shared};

/// For what macOS did not report.
const ROUND: Duration = Duration::from_secs(1);
/// While a blocked app still has to go.
const ROUND_BUSY: Duration = Duration::from_millis(150);
const ROUND_QUICK: Duration = Duration::from_millis(30);

/// How long the rounds stay quick after macOS reported an app: its windows
/// come later than the notice.
const QUICK_TIME: Duration = Duration::from_secs(1);

pub(crate) type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// What one blocked process has done so far.
struct Blocked {
    was_hidden: bool,
    /// Hidden only until the person answers macOS's question.
    asking: bool,
    on_screen_since: Option<Instant>,
    /// Where its windows were.
    display: Option<Rect>,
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
    opened: Opened,
    wake: Arc<Wake>,
    browsers: &'static [Browser],
    page: BlockPage,
    on_event: OnEvent,
) -> io::Result<()> {
    let reported = Arc::new(AtomicBool::new(false));
    listen(reported.clone(), wake.clone());
    let mut watcher = Watcher {
        held,
        opened,
        wake,
        reported,
        reported_at: None,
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
        let mut seen = 0;
        loop {
            let limit = autoreleasepool(|_| watcher.round());
            watcher.wake.sleep(&mut seen, limit);
        }
    })?;
    Ok(())
}

/// Sets `reported` and gives news each time an app starts, comes to the front
/// or shows again.
fn listen(reported: Arc<AtomicBool>, wake: Arc<Wake>) {
    let hear = RcBlock::new(move |_: NonNull<NSNotification>| {
        reported.store(true, Ordering::Relaxed);
        wake.news();
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: macOS sets these names before this program runs.
    let names = unsafe {
        [
            NSWorkspaceWillLaunchApplicationNotification,
            NSWorkspaceDidLaunchApplicationNotification,
            NSWorkspaceDidActivateApplicationNotification,
            NSWorkspaceDidUnhideApplicationNotification,
        ]
    };
    for name in names {
        // SAFETY: the block holds a flag and a wake, which any thread may use.
        unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &hear);
        }
    }
}

struct Watcher {
    held: Shared,
    opened: Opened,
    wake: Arc<Wake>,
    /// macOS reported an app that no round looked at yet.
    reported: Arc<AtomicBool>,
    reported_at: Option<Instant>,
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
    /// Gives the time until the next round, or `None` when only news can
    /// bring work.
    fn round(&mut self) -> Option<Duration> {
        if self.reported.swap(false, Ordering::Relaxed) {
            self.reported_at = Some(Instant::now());
        }
        // Before what is blocked: a person can open an app only after that changed.
        let opened = self.opened.lock().unwrap().take();
        let held = self.held.lock().unwrap().clone();
        let nothing_held = held.apps.is_empty() && held.sites.is_empty();
        let nothing_left =
            self.blocked.is_empty() && self.watched.is_empty() && self.shown.is_none();
        if nothing_held && nothing_left && opened.is_none() {
            return None;
        }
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
        if let Some(id) = opened
            && !held.blocks_app(&id)
            && !running.iter().any(|(app, _)| has_id(app, &id))
        {
            open(&id);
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
        Some(self.pause())
    }

    fn pause(&self) -> Duration {
        let quick = |at: Instant| at.elapsed() < QUICK_TIME;
        let busy =
            |one: &Blocked| one.asking || one.on_screen_since.is_some() || one.told.is_none();
        if self.reported_at.is_some_and(quick) {
            ROUND_QUICK
        } else if self.blocked.values().any(busy) {
            ROUND_BUSY
        } else {
            ROUND
        }
    }

    /// A thread that can't start now is tried again next round.
    fn watch_tabs(&self, browser: &'static Browser, pid: i32) -> Option<Arc<Watched>> {
        let known = self.watched.get(&pid).cloned();
        known.or_else(|| {
            let (held, page) = (self.held.clone(), self.page.clone());
            Watched::start(browser, pid, held, page, self.wake.clone()).ok()
        })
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
            display: None,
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
            state.display = Some(display_of(place));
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
                let display = state.display.unwrap_or_else(display_with_pointer);
                self.hidden_last = Some(self.pick(app, why, Place::Middle(display)));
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
                id: id(app),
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
pub(crate) fn processes(bundle_id: &str) -> Retained<NSArray<NSRunningApplication>> {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_id))
}

fn name(app: &NSRunningApplication) -> String {
    app.localizedName()
        .map(|name| name.to_string())
        .unwrap_or_default()
}

fn id(app: &NSRunningApplication) -> String {
    app.bundleIdentifier()
        .map(|id| id.to_string())
        .unwrap_or_default()
}

fn has_id(app: &NSRunningApplication, id: &str) -> bool {
    app.bundleIdentifier()
        .is_some_and(|known| known.to_string() == id)
}

/// Shows the app and brings it to the front, also when it has quit. An app in
/// the background may not do that to another one, and macOS itself can.
fn open(id: &str) {
    for app in processes(id) {
        app.unhide();
    }
    let workspace = NSWorkspace::sharedWorkspace();
    let app = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id));
    if let Some(app) = app {
        workspace.openURL(&app);
    }
}
