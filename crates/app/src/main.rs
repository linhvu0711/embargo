//! The app: the window, the menu bar, the block screen and the engine.

mod block_screen;
mod menu_bar;

use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;
use std::{fs, iter};

use block_screen::BlockScreen;
use embargo_app::appearance;
use embargo_app::command::{Change, LINK, PROGRAM};
use embargo_app::macos::MacOs;
use embargo_app::menu::Go;
use embargo_app::notices;
use embargo_app::page;
use embargo_app::permits::{self, Permits, Sight};
use embargo_app::screen::Leave;
use embargo_app::view::{Rules, Seen};
use embargo_app::window::{self, Ask, Window};
use embargo_core::{Refusal, Reply, Request, Update, View};
use embargo_engine::{Engine, Handle, Leaving};
use embargo_mac::permission::Permission;
use embargo_mac::{
    BROWSERS, Blocker, Event, NO_WINDOW, Page, PageFiles, Swapped, System, Updates, allow,
    app_icon, boot_id, browsers_here, come_to_front, command_link, installed_apps, is_in_front,
    is_kept_closed, open_browser, open_login_items, open_page, start_is_quiet, start_watcher,
};
use menu_bar::MenuBar;
use rune::{App, AppHandle, Chrome, Pixels, QuitReason, QuitResponse, Tx};
use rune_notify::Notification;

/// The notice after an update.
const UPDATED: &str = "updated";
const WHATS_NEW: &str = concat!(
    "https://github.com/linhvu0711/embargo/releases/tag/v",
    env!("CARGO_PKG_VERSION")
);

/// Where a person lets Embargo see the open site of each browser.
const AUTOMATION: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation";

/// Twice the widest icon in the window and the menu, for two pixels a point.
const ICON_SIDE: u32 = 128;

/// `on_reopen` takes a plain function, which holds no handle of its own.
static WINDOW: OnceLock<AppHandle<Window>> = OnceLock::new();
/// The menu and the block screen take a plain function too.
static MENU_BAR: OnceLock<MenuBar> = OnceLock::new();
static SCREEN: OnceLock<BlockScreen> = OnceLock::new();
static BLOCKER: OnceLock<Blocker> = OnceLock::new();
/// The blocker starts before the engine, which tells it what to block.
static RULES: OnceLock<InProcess> = OnceLock::new();

static PAGE: PageFiles = PageFiles {
    html: page::HTML,
    font: page::FONT,
};

/// Nothing when this Embargo can't update itself.
static UPDATES: OnceLock<Updates> = OnceLock::new();
/// For a window that opens later.
static UPDATE: Mutex<Update> = Mutex::new(Update::Unknown);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let quiet = start_is_quiet() || std::env::args().any(|argument| argument == NO_WINDOW);
    let folder = embargo_engine::folder().ok_or("Embargo can't find the person's home folder.")?;
    let mut app = App::new(window::spec())
        // Rune reads the arguments too, and `--no-window` is not one of its own.
        .args([])
        .chrome(Chrome {
            traffic_lights: Some((17.0, 17.0)),
            drag_regions: true,
            ..Chrome::DEFAULT
        })
        // Else Tab stops only at text fields on a Mac with its first settings.
        .tab_visits_controls(true)
        .windowless_if(move |why| quiet || why.is_login_item())
        .accessory()
        .keep_running()
        .release_gpu_when_closed()
        .on_focus(Window::focused)
        .on_ready({
            let mut started = false;
            move |_| {
                if !std::mem::replace(&mut started, true) {
                    show_window();
                }
            }
        })
        .on_reopen(|_, _, _| {
            // The `embargo` command opens the app again when it still starts,
            // and leaves it behind the other apps.
            if is_in_front() {
                show_window();
            }
            true
        });

    let window = WINDOW.get_or_init(|| app.handle());
    let blocker = Blocker::start(BROWSERS, &PAGE, BlockPage, |event| match event {
        Event::Cover(cover) => SCREEN.wait().cover(cover),
        Event::Uncover => SCREEN.wait().uncover(),
        Event::PageShown { .. } => {}
    })?;
    let blocker = BLOCKER.get_or_init(|| blocker);
    let menu_bar = MenuBar::add_to(&mut app);
    let menu_bar = MENU_BAR.get_or_init(|| menu_bar);
    let updates = Updates::start(|update| {
        *UPDATE.lock().unwrap() = update;
        show_updates();
    });
    if let Some(updates) = updates {
        UPDATES.get_or_init(|| updates);
    }
    // A click on a notice can also start Embargo, so this comes first.
    // Without it, macOS shows no notice while Embargo is the app in front.
    rune_notify::on_click(|click| {
        if click.id == UPDATED {
            open_page(WHATS_NEW);
        }
    });
    let look = Mutex::new(None);
    let until = Mutex::new(None);
    let seen = Mutex::new(Seen::default());
    let engine = Engine::start(&folder, System, &boot_id(), move |news| {
        // First, so that the screen knows why an app is free again.
        if let Some(screen) = SCREEN.get() {
            screen.show(&news.view);
        }
        blocker.block(news.held);
        if seen.lock().unwrap().is_new(&news.view) {
            blocker.page_news();
        }
        menu_bar.show(&news.view);
        for notice in &news.notices {
            let (title, line) = notices::words(notice);
            // The same words again take the place of the old ones.
            let notice = Notification::new(format!("{title} {line}"), title).body(line);
            rune_notify::post(&notice);
        }
        let now = Some(news.view.appearance);
        if std::mem::replace(&mut *look.lock().unwrap(), now) != now {
            window.set_color_scheme(appearance::scheme(news.view.appearance));
        }
        if let Some(updates) = updates
            && std::mem::replace(&mut *until.lock().unwrap(), news.until) != news.until
        {
            updates.blocks_run_until(news.until);
        }
    })?;
    let rules = InProcess(engine.handle());
    RULES.get_or_init(|| rules.clone());
    // Only now, since the watcher opens an Embargo that doesn't run.
    let started = thread::Builder::new()
        .name("watcher".into())
        .spawn(start_watcher);
    if let Err(error) = started {
        eprintln!("Embargo won't open by itself: {error}");
    }
    let screen = BlockScreen::add_to(&mut app, rules.clone(), leave);
    SCREEN.get_or_init(|| screen);
    menu_bar.start(rules.clone(), go)?;
    menu_bar.show(&rules.view());
    let app = app
        .on_quit_request_with_reason(may_quit)
        .init(|| new_window(rules));
    if engine.was_updated() {
        let title = concat!("Updated to ", env!("CARGO_PKG_VERSION"));
        rune_notify::post(&Notification::new(UPDATED, title).body("See what is new"));
    }
    engine.handle().has_started()?;
    app.run();
    Ok(())
}

/// The screens ask the engine straight, not over the socket.
#[derive(Clone)]
struct InProcess(Handle);

impl Rules for InProcess {
    fn ask(&self, request: Request) -> Result<Reply, Refusal> {
        self.0.ask(request)
    }

    fn view(&self) -> View {
        self.0.view()
    }

    fn use_pass(&self) -> Result<(), Refusal> {
        self.0.use_pass()
    }
}

fn new_window(rules: InProcess) -> Window {
    let mut window = Window::open(rules, ThisMac);
    window.data.ask_icon = Some(|id| ask_for_icon(AskedBy::Window, id));
    window.updates = updates();
    window
}

struct ThisMac;

impl MacOs for ThisMac {
    fn is_in_applications(&self) -> bool {
        Path::new(PROGRAM).exists()
    }

    fn has_command(&self) -> bool {
        fs::read_link(LINK).is_ok_and(|program| program == Path::new(PROGRAM))
    }

    /// Waits for a person who types a password.
    fn change_command(&self, change: Change) {
        let Some(window) = WINDOW.get() else { return };
        let started = thread::Builder::new()
            .name("command".into())
            .spawn(move || {
                let failed = match change {
                    Change::Install => command_link::install(PROGRAM, LINK).err(),
                    Change::Remove => command_link::remove(PROGRAM, LINK).err(),
                };
                window.update(|window, _| window.command_changed(failed));
            });
        if let Err(error) = started {
            eprintln!("The embargo command stays as it is: {error}");
            let failed =
                (change == Change::Remove).then(|| command_link::remove_in_terminal(PROGRAM, LINK));
            window.update(|window, _| window.command_changed(failed));
        }
    }

    fn ask_permits(&self, ask: permits::Ask) {
        let Some(window) = WINDOW.get() else { return };
        let allows = matches!(ask, permits::Ask::Allow(_));
        let started = thread::Builder::new()
            .name("permits".into())
            .spawn(move || match ask {
                permits::Ask::Look => look_at_permits(window, LOOK.lock().unwrap()),
                permits::Ask::LookEachSecond => {
                    if let Ok(one) = LOOK.try_lock() {
                        look_at_permits(window, one);
                    }
                }
                permits::Ask::Allow(browser) => {
                    allow(&browser);
                    look_at_permits(window, LOOK.lock().unwrap());
                    window.update(|window, _| {
                        window.browser_answered();
                        // macOS puts the browser it asked about in front.
                        come_to_front();
                    });
                }
                permits::Ask::BrowserSettings(browser) => {
                    open_page(AUTOMATION);
                    // macOS says nothing about a closed browser, also not that the
                    // person allowed it.
                    open_browser(&browser);
                }
                permits::Ask::LoginSettings => open_login_items(),
                permits::Ask::NoticeSettings => {
                    if let Err(error) = rune_notify::open_settings() {
                        eprintln!("Embargo can't open System Settings: {error:?}");
                    }
                }
            });
        if let Err(error) = started {
            eprintln!("Embargo can't ask macOS what it may do: {error}");
            if allows {
                window.update(|window, _| window.browser_answered());
            }
        }
    }

    fn ask_updates(&self, ask: Ask) {
        let Some(updates) = UPDATES.get() else { return };
        match ask {
            Ask::Check => updates.check(),
            Ask::Automatic(on) => updates.set_automatic(on),
        }
        show_updates();
    }
}

/// Call it on the main thread.
fn updates() -> window::Updates {
    window::Updates {
        automatic: UPDATES.get().is_some_and(|updates| updates.is_automatic()),
        state: UPDATE.lock().unwrap().clone(),
        ..window::Updates::default()
    }
}

fn show_updates() {
    if let Some(window) = WINDOW.get() {
        let updates = updates();
        window.update(|window, _| window.updates = updates);
    }
}

struct BlockPage;

impl Page for BlockPage {
    fn state(&self, page: &Swapped) -> String {
        page::state(RULES.wait(), &page.site, &page.address)
    }

    fn act(&self, page: &Swapped, pressed: &str) -> Option<String> {
        page::act(RULES.wait(), &page.site, &page.address, pressed)
    }
}

fn go(what: Go) {
    if let Some(menu_bar) = MENU_BAR.get() {
        menu_bar.close();
    }
    let Some(window) = WINDOW.get() else {
        return;
    };
    match what {
        Go::Away => {}
        Go::Open(page) => {
            window.update(move |window, _| window.go_to(page));
            show_window();
        }
        Go::NewList => {
            window.update(|window, _| window.open_list(None));
            show_window();
        }
        Go::Quit => window.request_quit(),
    }
}

fn leave(what: Leave) {
    if let Some(screen) = SCREEN.get() {
        screen.close();
    }
    if let Leave::Open(app) = what
        && let Some(blocker) = BLOCKER.get()
    {
        blocker.open(app);
    }
}

/// A strict block also holds Embargo itself, but never the whole Mac.
fn may_quit(window: &mut Window, why: QuitReason, _: &mut Tx) -> QuitResponse {
    let leaving = if why == QuitReason::SessionEnd {
        Leaving::LoggedOut
    } else if window.may_quit() {
        Leaving::Quit
    } else {
        show_window();
        return QuitResponse::Defer;
    };
    if let Some(InProcess(engine)) = RULES.get() {
        engine.will_quit(leaving);
    }
    QuitResponse::Quit
}

fn show_window() {
    if let Some(window) = WINDOW.get() {
        come_to_front();
        window.open();
        look_for_apps(window);
    }
}

/// Each time the window opens, since the person may have a new app.
fn look_for_apps(window: &'static AppHandle<Window>) {
    in_background("apps", move || {
        let apps = installed_apps();
        window.update(move |open, _| open.data.found(apps));
    });
}

/// The screen that shows an icon.
#[derive(Clone, Copy, PartialEq)]
enum AskedBy {
    Window,
    Menu,
}

static ICONS: OnceLock<Sender<(AskedBy, String)>> = OnceLock::new();

/// The icon of the app with this bundle ID comes in `add_icons`.
fn ask_for_icon(by: AskedBy, id: String) {
    let icons = ICONS.get_or_init(|| {
        let (ask, asked) = mpsc::channel();
        in_background("app-icons", move || answer_with_icons(&asked));
        ask
    });
    // Nobody listens when the thread did not start.
    let _ = icons.send((by, id));
}

/// Those that wait are read together, so that a page draws its rows once.
fn answer_with_icons(asked: &Receiver<(AskedBy, String)>) {
    while let Ok(first) = asked.recv() {
        let all: Vec<_> = iter::once(first).chain(asked.try_iter()).collect();
        let read = |by| {
            let ids = all.iter().filter(|one| one.0 == by);
            read_icons(ids.map(|(_, id)| id.clone()).collect(), ICON_SIDE)
        };
        let (window, menu) = (read(AskedBy::Window), read(AskedBy::Menu));
        if !window.is_empty() {
            WINDOW.wait().update(|open, _| open.data.add_icons(window));
        }
        if !menu.is_empty() {
            MENU_BAR.wait().add_icons(menu);
        }
    }
}

/// None for an app that has no icon.
fn read_icons(ids: Vec<String>, side: u32) -> Vec<(String, Option<Pixels>)> {
    let read = |id: String| {
        let icon = app_icon(&id, side);
        let icon = icon.map(|icon| Pixels::from_rgba(icon.side, icon.side, icon.rgba));
        (id, icon)
    };
    ids.into_iter().map(read).collect()
}

fn in_background(name: &str, work: impl FnOnce() + Send + 'static) {
    let started = thread::Builder::new().name(name.into()).spawn(work);
    if let Err(error) = started {
        eprintln!("Embargo can't read the apps on this Mac: {error}");
    }
}

/// One look at a time, so that the window never ends with an older one.
static LOOK: Mutex<()> = Mutex::new(());

fn look_at_permits(window: &AppHandle<Window>, _one: MutexGuard<'_, ()>) {
    let browsers = browsers_here().into_iter().map(|(browser, answer)| {
        let sight = match answer {
            None => Sight::CantSay,
            Some(Permission::Allowed) => Sight::Allowed,
            Some(Permission::Refused) => Sight::Refused,
            Some(Permission::NotAsked) => Sight::NotAsked,
        };
        permits::Browser {
            id: browser.bundle_id.into(),
            name: browser.name.into(),
            sight,
        }
    });
    let permits = Permits {
        stopped: is_kept_closed(),
        no_notices: no_notices(),
        browsers: browsers.collect(),
    };
    window.update_if(|window, _| {
        let changed = window.permits != permits;
        window.permits = permits;
        changed
    });
}

fn no_notices() -> bool {
    let (tell, told) = mpsc::channel();
    rune_notify::permission(move |permission| {
        // Nobody listens after the limit.
        let _ = tell.send(permission == rune_notify::Permission::Denied);
    });
    told.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
}
