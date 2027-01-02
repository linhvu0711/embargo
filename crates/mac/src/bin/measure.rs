//! Times how fast Embargo starts, hides an app, shows the block screen and opens
//! its window, and opens the tabs of a busy Mac. `scripts/measure.sh` starts it.
//!
//! measure times <Embargo.app> <home folder> <number of the try>
//!     One try of each time. Embargo isn't running yet, and a running block
//!     saved in the home folder holds Calculator. Prints one line a time: its
//!     name, a tab, and milliseconds or `never`.
//! measure close
//!     Clicks the close button of Embargo's window, and waits until it is gone.
//! measure tabs
//!     Opens pages until Safari and Chrome hold 50 tabs each. Only an app with
//!     Embargo's ID may ask them, so the script puts this program in one.

use std::process::{Child, Command, ExitCode};
use std::time::{Duration, Instant};
use std::{env, io, thread};

use embargo_mac::apple_events::{Descriptor, Target};
use embargo_mac::permission::{self, Now, Permission};
use embargo_mac::{BROWSERS, Browser, Rect, Tabs, Windows, display_of};
use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSApplication, NSRunningApplication};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
use objc2_foundation::NSString;

const EMBARGO: &str = "io.github.linhvu0711.embargo";
const CALCULATOR: &str = "com.apple.calculator";
const PAGE: &str = "https://example.com/";

const TABS: usize = 50;
const SAFARI: &str = "com.apple.Safari";
const BUSY: [&str; 2] = [SAFARI, "com.google.Chrome"];

/// A try that takes longer never ends.
const TRY_LIMIT: Duration = Duration::from_secs(10);
/// For what has to happen before a try can start.
const READY_LIMIT: Duration = Duration::from_secs(30);
const EVENT_LIMIT: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(3);
/// For the Mac to come to rest before each time.
const REST: Duration = Duration::from_millis(150);
/// How often Embargo looks for blocked apps while one is on screen.
const ROUND: u64 = 150;
/// The menu bar is lower, and so is the icon in it.
const LOW: f64 = 100.0;
/// From the top left of Embargo's window to the middle of its close button.
const CLOSE: f64 = 24.0;
/// Of a click in the corner of the display, which the menu bar and the Dock
/// leave free.
const CORNER: f64 = 5.0;
/// Between two clicks beside the block screen. It takes none while it is new.
const CLICK_TIME: Duration = Duration::from_millis(400);

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let work: Box<dyn FnOnce() -> Result<(), String> + Send> = match args[..] {
        ["times", app, home, nth] if nth.parse::<u64>().is_ok() => {
            let (app, home) = (app.to_owned(), format!("HOME={home}"));
            let nth = nth.parse().expect("the line above read it");
            Box::new(move || times(&app, &home, nth))
        }
        ["close"] => Box::new(close_window),
        ["tabs"] => Box::new(open_tabs),
        _ => {
            eprintln!("usage: measure times <Embargo.app> <home folder> <number> | close | tabs");
            return ExitCode::from(64);
        }
    };
    let working = thread::Builder::new()
        .name("measure".into())
        .spawn(move || {
            let done = autoreleasepool(|_| work());
            if let Err(error) = &done {
                eprintln!("{error}");
            }
            std::process::exit(i32::from(done.is_err()));
        });
    if let Err(error) = working {
        eprintln!("The measurement can't start its thread: {error}");
        return ExitCode::FAILURE;
    }
    // macOS keeps the running apps up to date only while this runs.
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    NSApplication::sharedApplication(main).run();
    ExitCode::SUCCESS
}

fn times(app: &str, home: &str, nth: u64) -> Result<(), String> {
    let show_calculator = ["-b", CALCULATOR];
    // A try starts at another point between two rounds each time.
    let rest = REST + Duration::from_millis(37 * nth % ROUND);

    let opening = open(&show_calculator)?;
    must(READY_LIMIT, "Calculator to open", || has_window(CALCULATOR))?;
    stop_waiting(opening);
    thread::sleep(rest);
    let start = ["--env", home, app, "--args", "--no-window"];
    time("Start-up", &start, || is_gone(CALCULATOR))?;

    put_block_screen_away(rest)?;
    // Embargo can hide it again between two looks. Then the block screen tells.
    let mut opened = false;
    time("Hiding an app", &show_calculator, || {
        let gone = is_gone(CALCULATOR);
        opened = opened || !gone || block_screen_is_up();
        opened && gone
    })?;

    put_block_screen_away(rest)?;
    time("Block screen", &show_calculator, block_screen_is_up)?;

    thread::sleep(rest);
    time("Window", &[app], || has_window(EMBARGO))?;
    stop_embargo()
}

/// While it comes up it takes the keyboard, and macOS then drops what `open`
/// asks for, so this waits for it first. It can also come back after a click,
/// so this ends once it has been gone for `rest`.
fn put_block_screen_away(rest: Duration) -> Result<(), String> {
    must(READY_LIMIT, "the block screen", block_screen_is_up)?;
    let corner = corner();
    let mut clicked: Option<Instant> = None;
    must(READY_LIMIT, "the block screen to close", || {
        if block_screen_is_up() {
            if clicked.is_none_or(|at| at.elapsed() > CLICK_TIME) {
                click(corner);
                clicked = Some(Instant::now());
            }
            return false;
        }
        thread::sleep(rest);
        !block_screen_is_up()
    })
}

fn close_window() -> Result<(), String> {
    let window = windows_of(EMBARGO, &Windows::on_screen()).next();
    let window = window.ok_or("Embargo has no window.")?;
    click(CGPoint {
        x: window.x + CLOSE,
        y: window.y + CLOSE,
    });
    must(READY_LIMIT, "Embargo's window to close", || {
        !has_window(EMBARGO)
    })?;
    // Over the buttons of the next window it would open their menu, and a
    // browser with an open menu opens no tabs.
    mouse(CGEventType::MouseMoved, corner());
    Ok(())
}

/// The bottom left of the main display.
fn corner() -> CGPoint {
    let main = display_of(Rect {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    });
    CGPoint {
        x: CORNER,
        y: main.height - CORNER,
    }
}

fn click(at: CGPoint) {
    mouse(CGEventType::LeftMouseDown, at);
    mouse(CGEventType::LeftMouseUp, at);
}

fn mouse(kind: CGEventType, at: CGPoint) {
    let event = CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Left);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

/// Opens something and prints how long it takes until `done`.
fn time(name: &str, what: &[&str], done: impl FnMut() -> bool) -> Result<(), String> {
    let start = Instant::now();
    let opening = open(what)?;
    match wait(TRY_LIMIT, done) {
        Some(end) => println!("{name}\t{}", end.duration_since(start).as_millis()),
        None => println!("{name}\tnever"),
    }
    stop_waiting(opening);
    Ok(())
}

fn open(what: &[&str]) -> Result<Child, String> {
    let open = Command::new("/usr/bin/open").args(what).spawn();
    open.map_err(|error: io::Error| format!("macOS can't start `open`: {error}"))
}

/// On a new Mac, `open` sometimes never returns.
fn stop_waiting(mut open: Child) {
    let _ = open.kill();
    let _ = open.wait();
}

fn stop_embargo() -> Result<(), String> {
    if let Some(app) = running(EMBARGO) {
        // A failure shows as an app that never quits.
        let _ = Command::new("/bin/kill")
            .arg(app.processIdentifier().to_string())
            .status();
    }
    must(READY_LIMIT, "Embargo to quit", || {
        running(EMBARGO).is_none()
    })
}

fn running(id: &str) -> Option<Retained<NSRunningApplication>> {
    let id = NSString::from_str(id);
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).firstObject()
}

/// The list of windows alone doesn't tell: it drops one for a few
/// milliseconds while the app comes to the front.
fn is_gone(id: &str) -> bool {
    running(id).is_some_and(|app| app.isHidden()) && !has_window(id)
}

fn block_screen_is_up() -> bool {
    windows_of(EMBARGO, &Windows::above()).any(|window| window.height > LOW)
}

/// The block screen and the menu bar icon are on other layers.
fn has_window(id: &str) -> bool {
    windows_of(id, &Windows::on_screen()).next().is_some()
}

fn windows_of(id: &str, windows: &Windows) -> impl Iterator<Item = Rect> {
    running(id)
        .into_iter()
        .flat_map(|app| windows.of(app.processIdentifier()))
}

fn wait(limit: Duration, mut done: impl FnMut() -> bool) -> Option<Instant> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if autoreleasepool(|_| done()) {
            return Some(Instant::now());
        }
        thread::sleep(PAUSE);
    }
    None
}

fn must(limit: Duration, what: &str, done: impl FnMut() -> bool) -> Result<(), String> {
    let came = wait(limit, done).map(drop);
    came.ok_or_else(|| format!("Waited {} s for {what}.", limit.as_secs()))
}

/// Safari ends up in front.
fn open_tabs() -> Result<(), String> {
    let busy = BROWSERS.iter().filter(|row| BUSY.contains(&row.bundle_id));
    // Each browser answers on its own, so neither waits for the other.
    thread::scope(|scope| {
        let filling: Result<Vec<_>, _> = busy
            .map(|browser| {
                thread::Builder::new()
                    .name(browser.name.into())
                    .spawn_scoped(scope, || autoreleasepool(|_| fill(browser)))
            })
            .collect();
        for browser in filling.map_err(|error| format!("A thread can't start: {error}"))? {
            browser.join().expect("filling a browser never panics")?;
        }
        Ok::<(), String>(())
    })?;
    let opening = open(&["-b", SAFARI])?;
    must(READY_LIMIT, "Safari to be in front", || {
        running(SAFARI).is_some_and(|app| app.isActive())
    })?;
    stop_waiting(opening);
    println!("{TABS} tabs in each");
    Ok(())
}

fn fill(browser: &Browser) -> Result<(), String> {
    let name = browser.name;
    let Tabs::Can { tab, address } = browser.tabs else {
        return Err(format!("{name} can't say which tabs it has."));
    };
    let opening = open(&["-b", browser.bundle_id, PAGE])?;
    must(READY_LIMIT, &format!("{name} to open"), || {
        has_window(browser.bundle_id)
    })?;
    stop_waiting(opening);
    let app = running(browser.bundle_id).ok_or_else(|| format!("{name} quit."))?;
    let target = Target::process(app.processIdentifier());
    let mut is_allowed = false;
    must(
        READY_LIMIT,
        &format!("macOS to answer about {name}"),
        || match permission::ask(browser) {
            Now::Says(permission) => {
                is_allowed = permission == Permission::Allowed;
                true
            }
            Now::Silent { .. } => false,
        },
    )?;
    if !is_allowed {
        return Err(format!("Embargo isn't allowed to see the tabs of {name}."));
    }
    let count = || {
        let every_tab = Descriptor::windows().every(tab).property(address);
        let open = target.get(&every_tab, EVENT_LIMIT);
        open.ok().flatten().map_or(0, |open| open.texts().len())
    };
    must(READY_LIMIT, &format!("the first tab of {name}"), || {
        count() > 0
    })?;
    let window = Descriptor::app().nth(*b"cwin", 1);
    let page = Descriptor::record(&[(address, &Descriptor::text(PAGE))]);
    let new = [
        (*b"kocl", &Descriptor::class(tab)),
        (*b"insh", &window.end_of(tab)),
        (*b"prdt", &page),
    ];
    for _ in count()..TABS {
        // A failure shows as a tab that isn't there.
        let _ = target.send(*b"core", *b"crel", &new, EVENT_LIMIT);
    }
    let open = count();
    if open < TABS {
        return Err(format!("{name} has {open} tabs, not {TABS}."));
    }
    Ok(())
}
