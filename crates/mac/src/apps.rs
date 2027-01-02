//! Watches the running apps and hides the blocked ones.

use std::collections::HashMap;
use std::io;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use embargo_core::{Found, Hiding, Hold, Screen, Step, Why};
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
    NSWorkspaceDidUnhideApplicationNotification, NSWorkspaceWillLaunchApplicationNotification,
};
use objc2_foundation::{NSArray, NSNotification, NSString};

use crate::block_page::BlockPage;
use crate::browsers::{Browser, Watched};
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

/// One running app, and what must happen with it.
struct Running {
    /// Read once: an app that quits loses its own.
    pid: i32,
    app: Retained<NSRunningApplication>,
    hold: Hold,
}

impl Running {
    fn new(app: Retained<NSRunningApplication>, hold: Hold) -> Self {
        Self {
            pid: app.processIdentifier(),
            app,
            hold,
        }
    }

    fn must_go(&self) -> bool {
        self.hold != Hold::Free
    }
}

/// The block screen that is up. `time` counts the hidings, so an app that was
/// opened again gets the screen again, also after the person closed it.
#[derive(Clone, PartialEq)]
struct Pick {
    pid: i32,
    time: u64,
    cover: Cover,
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
        hiding: Hiding::default(),
        started: Instant::now(),
        displays: HashMap::new(),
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
    hiding: Hiding,
    started: Instant,
    /// Where each app that must go had its windows.
    displays: HashMap<i32, Rect>,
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
            self.hiding.is_empty() && self.watched.is_empty() && self.shown.is_none();
        if nothing_held && nothing_left && opened.is_none() {
            return None;
        }
        let mut apps = Vec::new();
        for id in &held.apps {
            let blocked = |app| Running::new(app, Hold::Blocked(Why::App));
            apps.extend(processes(id).into_iter().map(blocked));
        }
        let mut watched = HashMap::new();
        for browser in self.browsers {
            if held.blocks_app(browser.bundle_id) {
                continue;
            }
            for app in processes(browser.bundle_id) {
                if held.sites.is_empty() {
                    apps.push(Running::new(app, Hold::Free));
                    continue;
                }
                let Some(tabs) = self.watch_tabs(browser, app.processIdentifier()) else {
                    continue;
                };
                tabs.set_in_front(app.isActive());
                let one = Running::new(app, tabs.hold());
                watched.insert(one.pid, tabs);
                apps.push(one);
            }
        }
        self.watched = watched;
        let places = self.places(&apps);
        let found = apps.iter().map(|one| Found {
            pid: one.pid,
            hold: one.hold,
            on_screen: places.contains_key(&one.pid),
            is_hidden: one.app.isHidden(),
        });
        let found: Vec<Found> = found.collect();
        let round = self.hiding.hear(&found, self.started.elapsed());
        let with_pid = |pid| {
            let one = apps.iter().find(|one| one.pid == pid);
            &*one.expect("core names only the apps it heard of").app
        };
        for pid in round.back {
            let app = with_pid(pid);
            app.unhide();
            app.activateWithOptions(NSApplicationActivationOptions::empty());
        }
        if let Some(id) = opened
            && !held.blocks_app(&id)
            && !apps
                .iter()
                .any(|one| one.must_go() && has_id(&one.app, &id))
        {
            open(&id);
        }
        for (pid, step) in round.steps {
            let app = with_pid(pid);
            // The answer is false even when it worked.
            match step {
                Step::Hide => app.hide(),
                Step::AskToQuit => app.terminate(),
            };
        }
        let pick = round
            .screen
            .map(|screen| self.pick(&screen, with_pid(screen.pid), &places));
        self.show(pick);
        Some(self.pause())
    }

    /// Where each app that must go has its windows, when it has any on screen.
    fn places(&mut self, apps: &[Running]) -> HashMap<i32, Rect> {
        let must_go = apps.iter().filter(|one| one.must_go());
        let pids: Vec<i32> = must_go.map(|one| one.pid).collect();
        self.displays.retain(|pid, _| pids.contains(pid));
        if pids.is_empty() {
            return HashMap::new();
        }
        let windows = Windows::on_screen();
        let places = pids.into_iter().filter_map(|pid| {
            let place = windows.of(pid).reduce(Rect::around)?;
            self.displays.insert(pid, display_of(place));
            Some((pid, place))
        });
        places.collect()
    }

    fn pause(&self) -> Duration {
        let quick = |at: Instant| at.elapsed() < QUICK_TIME;
        if self.reported_at.is_some_and(quick) {
            ROUND_QUICK
        } else if self.hiding.is_busy() {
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

    fn pick(
        &self,
        screen: &Screen,
        app: &NSRunningApplication,
        places: &HashMap<i32, Rect>,
    ) -> Pick {
        let over = screen.covers.iter().map(|pid| places[pid]);
        let place = match (over.reduce(Rect::around), &self.shown) {
            (Some(place), _) => Place::Over(place),
            // It stays on its display when the pointer leaves that one.
            (None, Some(shown)) if (shown.pid, shown.time) == (screen.pid, screen.time) => {
                return shown.clone();
            }
            (None, _) => {
                let display = self.displays.get(&screen.pid).copied();
                Place::Middle(display.unwrap_or_else(display_with_pointer))
            }
        };
        Pick {
            pid: screen.pid,
            time: screen.time,
            cover: Cover {
                app: name(app),
                id: id(app),
                why: screen.why,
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
