//! The app: the window, the menu bar, the block screen and the engine.

mod block_screen;
mod menu_bar;

use std::sync::{Mutex, OnceLock};
use std::thread;

use block_screen::BlockScreen;
use embargo_app::appearance;
use embargo_app::command::{Change, LINK, PROGRAM};
use embargo_app::menu::Go;
use embargo_app::model::ListId;
use embargo_app::notices;
use embargo_app::page;
use embargo_app::screen::Leave;
use embargo_app::view::Rules;
use embargo_app::window::{self, Ask, Window};
use embargo_core::{Refusal, Reply, Request, Update, View};
use embargo_engine::{Engine, Handle};
use embargo_mac::{
    BROWSERS, Blocker, Event, Page, PageFiles, Swapped, System, Updates, app_icon, come_to_front,
    command_link, installed_apps, is_in_front, open_page, start_is_quiet,
};
use menu_bar::MenuBar;
use rune::{App, AppHandle, Chrome, Pixels, QuitReason, QuitResponse, Tx};
use rune_notify::Notification;

/// Starts Embargo with no window, as the `embargo` command does.
const NO_WINDOW: &str = "--no-window";

/// The notice after an update.
const UPDATED: &str = "updated";
const WHATS_NEW: &str = concat!(
    "https://github.com/linhvu0711/embargo/releases/tag/v",
    env!("CARGO_PKG_VERSION")
);

/// Twice the widest icon on a screen with two pixels a point.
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
    let engine = Engine::start(&folder, System, move |news| {
        // First, so that the screen knows why an app is free again.
        if let Some(screen) = SCREEN.get() {
            screen.show(&news.view);
        }
        blocker.block(news.held);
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
    let mut window = Window::open(rules);
    window.change_command = Some(change_command);
    window.updates = updates();
    window.on_updates = Some(Box::new(|ask| {
        let Some(updates) = UPDATES.get() else { return };
        match ask {
            Ask::Check => updates.check(),
            Ask::Automatic(on) => updates.set_automatic(on),
        }
        show_updates();
    }));
    window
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

    fn act(&self, page: &Swapped, pressed: &str) -> String {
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
            window.update(|window, _| window.open_list(ListId::NEW));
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
    if why == QuitReason::SessionEnd || window.may_quit() {
        return QuitResponse::Quit;
    }
    show_window();
    QuitResponse::Defer
}

fn show_window() {
    if let Some(window) = WINDOW.get() {
        come_to_front();
        window.open();
        look_for_apps(window);
    }
}

/// Each time the window opens, since the person may have a new app. The names
/// come first, and the icons after them.
fn look_for_apps(window: &'static AppHandle<Window>) {
    in_background("apps", move || {
        let apps = installed_apps();
        window.update(move |open, _| {
            open.data.found(apps);
            let bare = open.data.apps.iter().filter(|app| app.icon.is_none());
            let ids: Vec<_> = bare.map(|app| app.id.clone()).collect();
            in_background("app-icons", move || read_icons(window, ids));
        });
    });
}

fn read_icons(window: &AppHandle<Window>, ids: Vec<String>) {
    let read = |id: String| {
        let icon = app_icon(&id, ICON_SIDE)?;
        Some((id, Pixels::from_rgba(icon.side, icon.side, icon.rgba)))
    };
    let icons: Vec<_> = ids.into_iter().filter_map(read).collect();
    window.update(move |open, _| {
        for (id, icon) in icons {
            if let Some(app) = open.data.apps.iter_mut().find(|app| app.id == id) {
                app.icon = Some(icon);
            }
        }
    });
}

fn in_background(name: &str, work: impl FnOnce() + Send + 'static) {
    let started = thread::Builder::new().name(name.into()).spawn(work);
    if let Err(error) = started {
        eprintln!("Embargo can't read the apps on this Mac: {error}");
    }
}

/// Waits for a person who types a password.
fn change_command(change: Change) {
    let Some(window) = WINDOW.get() else { return };
    let started = thread::Builder::new()
        .name("command".into())
        .spawn(move || {
            let failed = match change {
                Change::Install => command_link::install(PROGRAM, LINK).err(),
                Change::Remove => {
                    command_link::remove(PROGRAM, LINK);
                    None
                }
            };
            window.update(|window, _| window.command_changed(failed));
        });
    if let Err(error) = started {
        eprintln!("The embargo command stays as it is: {error}");
        window.update(|window, _| window.command_changed(None));
    }
}
