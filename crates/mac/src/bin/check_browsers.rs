//! Runs Embargo's own blocking code in one real browser and says in which
//! kinds of window it works. `scripts/check-browsers.sh` starts it.
//!
//! check_browsers --list
//!     The browsers on this Mac: bundle ID, a tab, name.
//! check_browsers <bundle id> <folder> [--times]
//!     Writes `result.txt` in the folder, one line per case. With --times,
//!     also how long 20 swaps took. The folder holds two pipes: the check
//!     writes `keys` to `asks`, and the script writes `pressed` or `refused`
//!     to `answers`.
//!
//! No line holds a page address.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::ptr::NonNull;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use block2::RcBlock;
use embargo_core::{Held, Why};
use embargo_mac::apple_events::{Code, Descriptor, Failure, Permission, Target, WINDOW};
use embargo_mac::{BROWSERS, Blocker, Browser, Event, Page, PageFiles, Place, Swapped, Tabs};
use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{
    NSApplication, NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidLaunchApplicationNotification, NSWorkspaceDidTerminateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSString};

const BLOCKED: &str = "https://www.youtube.com/";
const ALLOWED: &str = "https://example.com/";

const EVENT_LIMIT: Duration = Duration::from_secs(10);
const START_LIMIT: Duration = Duration::from_secs(30);
/// For one question about permission, which macOS answers within a second or never.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);
const FIRST_WINDOW_LIMIT: Duration = Duration::from_secs(15);
const NO_NEW_WINDOW_FOR: Duration = Duration::from_secs(3);
const WINDOW_TRIES: usize = 3;
const FRONT_LIMIT: Duration = Duration::from_secs(10);
const QUIT_LIMIT: Duration = Duration::from_secs(30);
const SWAP_LIMIT: Duration = Duration::from_secs(10);
/// The person reads and answers macOS's question about System Events.
const KEYS_LIMIT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(50);

const TRIES: usize = 20;
const GOAL: Duration = Duration::from_millis(300);

const OPEN_BEFORE: &str = "open before Embargo started";
const FRONT: &str = "front window";
const SECOND: &str = "second window";
const BACKGROUND: &str = "background tab";
const PRIVATE: &str = "private window";
const WHOLE: &str = "blocked as a whole";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (id, folder, times) = match args[..] {
        ["--list"] => {
            for browser in BROWSERS.iter().filter(|row| installed(row)) {
                println!("{}\t{}", browser.bundle_id, browser.name);
            }
            return ExitCode::SUCCESS;
        }
        [id, folder] => (id, folder, false),
        [id, folder, "--times"] => (id, folder, true),
        _ => {
            eprintln!("usage: check_browsers --list | <bundle id> <folder> [--times]");
            return ExitCode::from(64);
        }
    };
    let Some(row) = BROWSERS.iter().position(|row| row.bundle_id == id) else {
        eprintln!("Embargo doesn't know the browser {id}.");
        return ExitCode::from(64);
    };
    let folder = PathBuf::from(folder);
    let checking = thread::Builder::new().name("check".into()).spawn(move || {
        let lines = autoreleasepool(|_| check(&BROWSERS[row..=row], &folder, times));
        let written = fs::write(folder.join("result.txt"), lines.join("\n") + "\n");
        std::process::exit(i32::from(written.is_err()));
    });
    if let Err(error) = checking {
        eprintln!("The check can't start its thread: {error}");
        return ExitCode::FAILURE;
    }
    // macOS gives its notices, and keeps the running apps up to date, only
    // while this runs.
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    NSApplication::sharedApplication(main).run();
    ExitCode::SUCCESS
}

fn installed(browser: &Browser) -> bool {
    let id = NSString::from_str(browser.bundle_id);
    NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&id)
        .is_some()
}

fn running(browser: &Browser) -> Option<Retained<NSRunningApplication>> {
    let id = NSString::from_str(browser.bundle_id);
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).firstObject()
}

/// Opens the browser, or brings it to the front. On a new Mac, `open`
/// sometimes never returns, so nothing waits for it: it ends with this.
struct Opening(Option<Child>);

impl Opening {
    fn start(browser: &Browser) -> Self {
        let open = Command::new("/usr/bin/open")
            .args(["-b", browser.bundle_id])
            .spawn();
        if let Err(error) = &open {
            explain(browser, &format!("macOS can't start `open`: {error}"));
        }
        Self(open.ok())
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        if let Some(open) = &mut self.0 {
            let _ = open.kill();
            let _ = open.wait();
        }
    }
}

/// What macOS says about the browser.
#[derive(Clone, Copy, PartialEq)]
enum Notice {
    Opened,
    Quit,
}

/// Hears each notice about the browser from now on.
fn listen(browser: &'static Browser) -> Receiver<Notice> {
    let (sender, notices) = mpsc::channel();
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: macOS sets both names before this program runs.
    let names = unsafe {
        [
            (NSWorkspaceDidLaunchApplicationNotification, Notice::Opened),
            (NSWorkspaceDidTerminateApplicationNotification, Notice::Quit),
        ]
    };
    for (name, notice) in names {
        let sender = sender.clone();
        let hear = RcBlock::new(move |about: NonNull<NSNotification>| {
            // SAFETY: macOS keeps it alive during this call.
            let about = unsafe { about.as_ref() };
            if app_of(about).as_deref() == Some(browser.bundle_id) {
                let _ = sender.send(notice);
            }
        });
        // SAFETY: the block holds a sender, a notice and a static browser,
        // which any thread may use.
        unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &hear);
        }
    }
    notices
}

/// The bundle ID of the app a notice is about.
fn app_of(notice: &NSNotification) -> Option<String> {
    // SAFETY: macOS sets the key before this program runs.
    let key = unsafe { NSWorkspaceApplicationKey };
    let app = notice.userInfo()?.objectForKey(key)?;
    let app = app.downcast::<NSRunningApplication>().ok()?;
    Some(app.bundleIdentifier()?.to_string())
}

fn heard(browser: &Browser, notices: &Receiver<Notice>, notice: Notice, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while let Ok(heard) = notices.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if heard == notice {
            return true;
        }
    }
    let what = match notice {
        Notice::Opened => "macOS to say that it opened",
        Notice::Quit => "macOS to say that it quit",
    };
    gave_up(browser, limit, what);
    false
}

/// Edge and Opera stay open when they are asked to quit. This signal ends
/// them, and lets each browser close in order.
fn stop(app: &NSRunningApplication) {
    // A failure shows as a browser that never quits.
    let _ = Command::new("/bin/kill")
        .arg(app.processIdentifier().to_string())
        .status();
}

/// `row` is one row of `BROWSERS`, so the blocker leaves every other browser
/// alone.
fn check(row: &'static [Browser], folder: &Path, times: bool) -> Vec<String> {
    let browser = &row[0];
    let notices = listen(browser);
    let ran_before = running(browser).is_some();
    let _opening = Opening::start(browser);
    let opened = ran_before || heard(browser, &notices, Notice::Opened, START_LIMIT);
    let Some(app) = running(browser).filter(|_| opened) else {
        return vec![line(browser, "open", Outcome::Failed)];
    };
    let mut lines = match browser.tabs {
        Tabs::Cannot => {
            let events = start(row);
            vec![line(browser, WHOLE, blocked_whole(browser, &events))]
        }
        Tabs::Can { tab, address } => {
            let check = Check {
                browser,
                words: Words::of(browser),
                target: Target::process(app.processIdentifier()),
                app: app.clone(),
                tab,
                address,
                folder,
            };
            check.run(row, times)
        }
    };
    if !ran_before {
        stop(&app);
        if !heard(browser, &notices, Notice::Quit, QUIT_LIMIT) {
            lines.push(line(browser, "quit", Outcome::Failed));
        }
    }
    lines
}

fn list() -> Held {
    Held {
        apps: Vec::new(),
        sites: vec!["youtube.com".into()],
    }
}

/// The page of the app, in one fixed state.
struct Fixed;

static FILES: PageFiles = PageFiles {
    html: include_str!("../../../app/src/page.html"),
    font: include_bytes!("../../../app/assets/WixMadeforDisplay.ttf"),
};

impl Page for Fixed {
    fn state(&self, _: &Swapped) -> String {
        r##"{
            "site": "youtube.com", "mark": {"ground": "#ff0000", "letter": "Y"},
            "access": "blocked", "many": false, "tone": "hard",
            "title": "youtube.com is blocked", "line": "Social, until 17:00",
            "lengths": [5, 30, 5],
            "blocks": [{
                "id": 2, "name": "Social", "level": "hard", "chip": "Hard",
                "tone": "hard", "wall": [10.5, 23.0], "lit": 29,
                "time": "2:23:48", "under": "until 17:00",
                "about": {"pick": 5}, "small": "after a 30 s wait",
                "buttons": [
                    {"key": "ask", "main": true, "words": "Take 5 min", "press": {"Break": 5}},
                    {"key": "stop", "main": false, "words": "Stop block", "press": "Stop"}
                ],
                "refused": null
            }]
        }"##
        .into()
    }

    fn act(&self, page: &Swapped, _: &str) -> String {
        self.state(page)
    }
}

fn start(row: &'static [Browser]) -> Receiver<Event> {
    let (sender, events) = mpsc::channel();
    // It ends with this process.
    let blocker = Blocker::start(row, &FILES, Fixed, move |event| {
        let _ = sender.send(event);
    })
    .expect("the page server starts");
    blocker.block(list());
    events
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Passed,
    Failed,
    NotAllowed,
}

impl From<bool> for Outcome {
    fn from(passed: bool) -> Self {
        if passed { Self::Passed } else { Self::Failed }
    }
}

fn line(browser: &Browser, case: &str, outcome: Outcome) -> String {
    let outcome = match outcome {
        Outcome::Passed => "passed",
        Outcome::Failed => "failed",
        Outcome::NotAllowed => "not allowed",
    };
    format!("{}: {case}: {outcome}", browser.name)
}

/// The blocker puts the screen in the middle only once the browser has no
/// window left on screen.
fn blocked_whole(browser: &Browser, events: &Receiver<Event>) -> Outcome {
    let end = Instant::now() + SWAP_LIMIT;
    while let Ok(event) = events.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if let Event::Cover(cover) = event {
            let gone = matches!(cover.place, Place::Middle(_));
            return Outcome::from(gone && cover.why == Why::CantSay);
        }
    }
    gave_up(browser, SWAP_LIMIT, "the block screen");
    Outcome::Failed
}

/// How each browser words the things the check needs and Embargo doesn't.
struct Words {
    window: Code,
    private: Private,
}

enum Private {
    /// A new window takes a mode, in Chrome's family.
    Mode,
    /// No command makes one, so the script presses the keys.
    Keys,
}

const MODE: Code = *b"mode";

impl Words {
    fn of(browser: &Browser) -> Self {
        match browser.bundle_id {
            "com.apple.Safari" => Self {
                window: *b"docu",
                private: Private::Keys,
            },
            _ => Self {
                window: WINDOW,
                private: Private::Mode,
            },
        }
    }
}

struct Check<'a> {
    browser: &'a Browser,
    words: Words,
    target: Target,
    app: Retained<NSRunningApplication>,
    tab: Code,
    address: Code,
    folder: &'a Path,
}

/// A window the check opened itself, by its ID.
struct Window(Descriptor);

impl Check<'_> {
    fn run(&self, row: &'static [Browser], times: bool) -> Vec<String> {
        const CASES: [&str; 5] = [OPEN_BEFORE, FRONT, SECOND, BACKGROUND, PRIVATE];
        let all = |outcome| CASES.map(|case| line(self.browser, case, outcome)).to_vec();

        let ready = self.wait(START_LIMIT, "it to answer about permission", || {
            let now = self.permission();
            now.map(|now| now.filter(|now| *now != Permission::Gone))
                .transpose()
        });
        let permission = match ready {
            Some(Ok(permission)) => permission,
            Some(Err(error)) => {
                self.explain(&format!("can't start the thread for permission: {error}"));
                return all(Outcome::Failed);
            }
            None => return all(Outcome::Failed),
        };
        if permission != Permission::Allowed && self.target.permission(true) != Permission::Allowed
        {
            return all(Outcome::NotAllowed);
        }
        let list = list();
        let every_tab = Descriptor::windows().every(self.tab);
        let open_now = self.wait(START_LIMIT, "the addresses of its tabs", || {
            self.addresses(&every_tab)
        });
        let Some(open_now) = open_now else {
            return all(Outcome::Failed);
        };
        if open_now.iter().any(|page| list.site(page).is_some()) {
            eprintln!("Close the youtube.com tabs in {} first.", self.browser.name);
            return all(Outcome::NotAllowed);
        }

        if !self.let_first_windows_open() {
            return all(Outcome::Failed);
        }
        let before = self.open_window().and_then(|window| {
            let tab = self.tab_of(&window, 1);
            self.go(&tab, BLOCKED).ok()?;
            let opened = self.wait(SWAP_LIMIT, "the blocked page to open", || {
                let page = self.address_of(&tab)?;
                list.site(&page).map(drop)
            });
            if opened.is_none() {
                self.close(&window);
            }
            opened.map(|()| window)
        });
        let events = start(row);
        let mut results = vec![(
            OPEN_BEFORE,
            Outcome::from(before.is_some_and(|window| {
                let shown = self.shown(&events, &window);
                self.close(&window);
                shown.is_some()
            })),
        )];

        let first = self.open_window();
        results.push((FRONT, self.swaps_in(&events, first.as_ref())));
        let second = self.open_window();
        results.push((SECOND, self.swaps_in(&events, second.as_ref())));
        for window in [first, second].iter().flatten() {
            self.close(window);
        }
        results.push((BACKGROUND, self.swaps_behind()));
        results.push((PRIVATE, self.swaps_in_private(&events)));

        let passed = results.iter().all(|(_, result)| *result == Outcome::Passed);
        let mut lines: Vec<String> = results
            .iter()
            .map(|(case, result)| line(self.browser, case, *result))
            .collect();
        if times && passed {
            lines.push(self.times(&events));
        }
        lines
    }

    /// Opens a blocked page in the window's one tab and waits for the swap.
    fn swaps_in(&self, events: &Receiver<Event>, window: Option<&Window>) -> Outcome {
        let swapped = window.is_some_and(|window| {
            self.go(&self.tab_of(window, 1), BLOCKED).is_ok()
                && self.shown(events, window).is_some()
        });
        swapped.into()
    }

    /// Opens a blocked page in a tab that stays behind another one.
    fn swaps_behind(&self) -> Outcome {
        let Some(window) = self.open_window() else {
            return Outcome::Failed;
        };
        let behind = self.tab_of(&window, 1);
        let swapped = self.add_tab_in_front(&window)
            && self.go(&behind, BLOCKED).is_ok()
            && self
                .wait(SWAP_LIMIT, "the block page in the tab behind", || {
                    self.holds_block_page(&behind).then_some(())
                })
                .is_some();
        self.close(&window);
        swapped.into()
    }

    fn swaps_in_private(&self, events: &Receiver<Event>) -> Outcome {
        let window = match self.words.private {
            Private::Mode => {
                let mode = (MODE, &Descriptor::text("incognito"));
                self.new_window(|| self.make(self.words.window, &[mode]))
                    .filter(|window| {
                        let mode = self.get(&window.0.property(MODE));
                        mode.is_ok_and(|mode| mode.texts() == ["incognito"])
                    })
            }
            Private::Keys => {
                // The keys go to the app in front. A browser with no window
                // makes one now, and that one isn't private.
                if !self.bring_to_front() {
                    return Outcome::Failed;
                }
                let Some(before) = self.window_ids() else {
                    return Outcome::Failed;
                };
                let pressed = self.press_keys();
                if pressed != Outcome::Passed {
                    return pressed;
                }
                self.window_since(&before, &Ok(()))
            }
        };
        let outcome = self.swaps_in(events, window.as_ref());
        if let Some(window) = window {
            self.close(&window);
        }
        outcome
    }

    /// The script presses the keys: it runs in the person's Terminal, which
    /// may already have the Accessibility permission.
    fn press_keys(&self) -> Outcome {
        let (sender, answers) = mpsc::channel();
        let pipe = self.folder.join("answers");
        // It ends with this process when no answer comes.
        let asked = thread::Builder::new()
            .name("answers".into())
            .spawn(move || {
                let mut answer = String::new();
                let read =
                    File::open(pipe).and_then(|pipe| BufReader::new(pipe).read_line(&mut answer));
                if read.is_ok() {
                    let _ = sender.send(answer);
                }
            })
            .and_then(|_| fs::write(self.folder.join("asks"), "keys\n"));
        if let Err(error) = asked {
            self.explain(&format!("can't ask the script for keys: {error}"));
            return Outcome::Failed;
        }
        match answers.recv_timeout(KEYS_LIMIT).as_deref() {
            Ok("pressed\n") => Outcome::Passed,
            Ok(_) => Outcome::NotAllowed,
            Err(_) => {
                self.gave_up(KEYS_LIMIT, "the script to press the keys");
                Outcome::Failed
            }
        }
    }

    fn times(&self, events: &Receiver<Event>) -> String {
        let name = self.browser.name;
        let mut times = Vec::new();
        if let Some(window) = self.open_window() {
            let tab = self.tab_of(&window, 1);
            for n in 0..TRIES {
                // A try starts at another point between two rounds each time.
                thread::sleep(PAUSE * 4 + Duration::from_millis(37 * n as u64 % 150));
                let start = Instant::now();
                if self.go(&tab, BLOCKED).is_ok()
                    && let Some(at) = self.shown(events, &window)
                {
                    times.push(at.duration_since(start));
                }
            }
            self.close(&window);
        }
        times.sort();
        let ms = |n: usize| times[n].as_millis();
        let came = times.len();
        if came == 0 {
            return format!("{name}: median of {TRIES}: failed, none came");
        }
        let median = (times[(came - 1) / 2] + times[came / 2]) / 2;
        let result = if came < TRIES {
            ": failed"
        } else if median >= GOAL {
            ": too slow"
        } else {
            ""
        };
        format!(
            "{name}: median {} ms, {came} of {TRIES} came ({} to {}){result}",
            median.as_millis(),
            ms(0),
            ms(came - 1),
        )
    }

    /// When the block page in the window's first tab was painted. A browser
    /// paints only what is in sight, and a new one opens its welcome page in
    /// front, so the tab comes to the front again each second.
    fn shown(&self, events: &Receiver<Event>, window: &Window) -> Option<Instant> {
        let tab = self.tab_of(window, 1);
        // A page can be painted before the tab gives its address.
        let mut painted = Vec::new();
        let end = Instant::now() + SWAP_LIMIT;
        while Instant::now() < end {
            match events.recv_timeout(Duration::from_secs(1)) {
                Ok(Event::PageShown { address, at }) => painted.push((address, at)),
                Ok(_) => {}
                Err(_) => {
                    // A browser that can't do this has it in front already.
                    let _ = self.set(&window.0.property(*b"pidx"), &Descriptor::number(1));
                    let _ = self.select(window, 1);
                }
            }
            if let Some(page) = self.address_of(&tab)
                && let Some((_, at)) = painted.iter().find(|(address, _)| *address == page)
            {
                return Some(*at);
            }
        }
        self.gave_up(
            SWAP_LIMIT,
            if self.holds_block_page(&tab) {
                "the block page to be painted; the tab holds it"
            } else {
                "the block page to be painted; the tab doesn't hold it"
            },
        );
        None
    }

    fn holds_block_page(&self, tab: &Descriptor) -> bool {
        self.address_of(tab)
            .is_some_and(|page| page.starts_with("http://127.0.0.1:"))
    }

    fn explain(&self, what: &str) {
        explain(self.browser, what);
    }

    fn gave_up(&self, limit: Duration, what: &str) {
        gave_up(self.browser, limit, what);
    }

    /// Asks again until there is an answer, but not longer than `limit`.
    fn wait<T>(
        &self,
        limit: Duration,
        what: &str,
        mut ask: impl FnMut() -> Option<T>,
    ) -> Option<T> {
        let end = Instant::now() + limit;
        loop {
            if let Some(answer) = ask() {
                return Some(answer);
            }
            if Instant::now() >= end {
                self.gave_up(limit, what);
                return None;
            }
            thread::sleep(PAUSE);
        }
    }

    /// macOS sometimes never answers about a browser that just started, so
    /// a thread of its own asks, and `None` means to ask again. The error is
    /// that the thread can't start.
    fn permission(&self) -> io::Result<Option<Permission>> {
        let (sender, answer) = mpsc::channel();
        let pid = self.app.processIdentifier();
        thread::Builder::new()
            .name("permission".into())
            .spawn(move || {
                let _ = sender.send(Target::process(pid).permission(false));
            })?;
        Ok(answer.recv_timeout(ANSWER_LIMIT).ok())
    }

    /// A browser with no window makes one now.
    fn bring_to_front(&self) -> bool {
        let _opening = Opening::start(self.browser);
        self.wait(FRONT_LIMIT, "it to be in front with a window", || {
            (self.app.isActive() && !self.window_ids()?.is_empty()).then_some(())
        })
        .is_some()
    }

    /// A browser that just started opens a window by itself. Without this
    /// wait it could be taken for one of the check's.
    fn let_first_windows_open(&self) -> bool {
        let mut last = (0, Instant::now());
        self.wait(FIRST_WINDOW_LIMIT, "its first windows to open", || {
            let count = self.window_ids()?.len();
            if count != last.0 {
                last = (count, Instant::now());
            }
            (count > 0 && last.1.elapsed() >= NO_NEW_WINDOW_FOR).then_some(())
        })
        .is_some()
    }

    /// Vivaldi sometimes makes a window that shows its start page for good,
    /// whatever page its tab holds, so another one takes its place.
    fn open_window(&self) -> Option<Window> {
        for _ in 0..WINDOW_TRIES {
            let window = self.new_window(|| self.make(self.words.window, &[]))?;
            self.go(&self.tab_of(&window, 1), ALLOWED).ok()?;
            if !self.bring_to_front() {
                self.close(&window);
                return None;
            }
            let shows = self.wait(SWAP_LIMIT, "a new window to show its tab", || {
                self.shows_its_tab(&window).then_some(())
            });
            if shows.is_some() {
                return Some(window);
            }
            self.close(&window);
        }
        None
    }

    /// The title of a window starts with the title of the page it shows.
    fn shows_its_tab(&self, window: &Window) -> bool {
        const TITLE: Code = *b"pnam";
        let title = |of: &Descriptor| self.get(&of.property(TITLE)).ok()?.texts().pop();
        let page = title(&self.tab_of(window, 1)).filter(|page| !page.is_empty());
        page.zip(title(&window.0))
            .is_some_and(|(page, window)| window.starts_with(&page))
    }

    /// The window that is there after `make` and wasn't before.
    /// Opera makes one and answers with an error, so only the window counts.
    fn new_window(&self, make: impl FnOnce() -> Result<(), Failure>) -> Option<Window> {
        let before = self.window_ids()?;
        self.window_since(&before, &make())
    }

    fn window_since(&self, before: &[Descriptor], made: &Result<(), Failure>) -> Option<Window> {
        let window = self.wait(SWAP_LIMIT, "a new window", || {
            let new = self
                .window_ids()?
                .into_iter()
                .find(|id| !before.iter().any(|old| old.texts() == id.texts()))?;
            Some(Window(Descriptor::app().with_id(WINDOW, &new)))
        });
        let Some(window) = window else {
            let now = self.window_ids().map(|ids| ids.len());
            self.explain(&format!(
                "no new window came, {made:?}, {} before and {now:?} now",
                before.len()
            ));
            return None;
        };
        let tab = self.tab_of(&window, 1);
        let address = self.wait(SWAP_LIMIT, "the address of its tab", || {
            self.address_of(&tab)
        });
        if address.is_none() {
            let answer = self.get(&tab.property(self.address)).map(drop);
            self.explain(&format!("the new window's tab has no address, {answer:?}"));
            self.close(&window);
            return None;
        }
        Some(window)
    }

    fn window_ids(&self) -> Option<Vec<Descriptor>> {
        let ids = self.get(&Descriptor::windows().property(*b"ID  ")).ok()?;
        Some(ids.items())
    }

    fn add_tab_in_front(&self, window: &Window) -> bool {
        let params: [(Code, &Descriptor); 3] = [
            (*b"kocl", &Descriptor::class(self.tab)),
            (*b"insh", &window.0.end_of(self.tab)),
            (
                *b"prdt",
                &Descriptor::record(&[(self.address, &Descriptor::text(ALLOWED))]),
            ),
        ];
        // Opera makes a tab too, and answers with an error.
        let _ = self.target.send(*b"core", *b"crel", &params, EVENT_LIMIT);
        let tab = self.tab_of(window, 2);
        self.wait(SWAP_LIMIT, "a second tab", || self.address_of(&tab))
            .is_some()
            && self.select(window, 2).is_ok()
    }

    /// Puts a tab in front of the others in its window.
    fn select(&self, window: &Window, place: i32) -> Result<(), Failure> {
        let own = &window.0;
        if self.browser.bundle_id == "com.apple.Safari" {
            self.set(&own.property(*b"cTab"), &self.tab_of(window, place))
        } else {
            self.set(&own.property(*b"acTI"), &Descriptor::number(place))
        }
    }

    fn make(&self, class: Code, properties: &[(Code, &Descriptor)]) -> Result<(), Failure> {
        let class = Descriptor::class(class);
        let properties = Descriptor::record(properties);
        let params = [(*b"kocl", &class), (*b"prdt", &properties)];
        self.target
            .send(*b"core", *b"crel", &params, EVENT_LIMIT)
            .map(drop)
    }

    /// Closes the tabs first: some browsers ask before they close a window
    /// that has more than one.
    fn close(&self, window: &Window) {
        let window = &window.0;
        let tabs = self.addresses(&window.every(self.tab));
        for _ in 1..tabs.map_or(1, |tabs| tabs.len()) {
            self.close_one(&window.nth(self.tab, 1));
        }
        self.close_one(window);
    }

    /// What stays open does no harm.
    fn close_one(&self, what: &Descriptor) {
        let _ = self
            .target
            .send(*b"core", *b"clos", &[(*b"----", what)], EVENT_LIMIT);
    }

    fn tab_of(&self, window: &Window, place: i32) -> Descriptor {
        window.0.nth(self.tab, place)
    }

    fn go(&self, tab: &Descriptor, page: &str) -> Result<(), Failure> {
        self.set(&tab.property(self.address), &Descriptor::text(page))
    }

    fn address_of(&self, tab: &Descriptor) -> Option<String> {
        self.addresses(tab)?.pop()
    }

    fn addresses(&self, tabs: &Descriptor) -> Option<Vec<String>> {
        let addresses = self.get(&tabs.property(self.address)).ok()?;
        Some(addresses.texts())
    }

    fn get(&self, what: &Descriptor) -> Result<Descriptor, Failure> {
        const NO_ANSWER: Failure = Failure::Other(0);
        self.target.get(what, EVENT_LIMIT)?.ok_or(NO_ANSWER)
    }

    fn set(&self, what: &Descriptor, value: &Descriptor) -> Result<(), Failure> {
        self.target.set(what, value, EVENT_LIMIT)
    }
}

/// Never with a page address.
fn explain(browser: &Browser, what: &str) {
    eprintln!("{}: {what}", browser.name);
}

/// Says what a wait that reached its limit was for.
fn gave_up(browser: &Browser, limit: Duration, what: &str) {
    explain(browser, &format!("waited {} s for {what}", limit.as_secs()));
}
