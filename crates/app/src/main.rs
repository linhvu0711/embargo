//! The menu bar icon, the window and the block screen.

mod block_screen;

use std::sync::{Mutex, OnceLock};
use std::thread;

use block_screen::BlockScreen;
use embargo_app::appearance;
use embargo_app::command::{Change, LINK, PROGRAM};
use embargo_app::view::Rules;
use embargo_app::window::{self, Ask, Window};
use embargo_core::{Refusal, Reply, Request, Update, View};
use embargo_engine::{Engine, Handle};
use embargo_mac::{
    BROWSERS, Blocker, Event, System, Updates, app_icon, come_to_front, command_link,
    installed_apps, is_in_front, open_page, start_is_quiet,
};
use rune::{App, AppHandle, Chrome, Pixels, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use rune_notify::Notification;

const QUIT: &str = "quit";
/// Starts Embargo with no window, as the `embargo` command does.
const NO_WINDOW: &str = "--no-window";

/// The notice after an update.
const UPDATED: &str = "updated";
const WHATS_NEW: &str = concat!(
    "https://github.com/linhvu0711/embargo/releases/tag/v",
    env!("CARGO_PKG_VERSION")
);

/// 22 points at twice the pixels. macOS colors it to suit the menu bar.
const MENU_BAR_ICON: &[u8] = include_bytes!("../assets/menu-bar.png");

/// Twice the widest icon on a screen with two pixels a point.
const ICON_SIDE: u32 = 128;

/// `on_reopen` takes a plain function, which holds no handle of its own.
static WINDOW: OnceLock<AppHandle<Window>> = OnceLock::new();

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

    let screen = BlockScreen::add_to(&mut app);
    let handle = WINDOW.get_or_init(|| app.handle());
    let blocker = Blocker::start(BROWSERS, move |event| match event {
        Event::Cover(cover) => screen.cover(cover),
        Event::Uncover => screen.uncover(),
        Event::PageShown { .. } => {}
    })?;
    let updates = Updates::start(|update| {
        *UPDATE.lock().unwrap() = update;
        show_updates();
    });
    if let Some(updates) = updates {
        UPDATES.get_or_init(|| updates);
    }
    let until = Mutex::new(None);
    let engine = Engine::start(&folder, System, move |news| {
        blocker.block(news.held);
        if let Some(updates) = updates
            && std::mem::replace(&mut *until.lock().unwrap(), news.until) != news.until
        {
            updates.blocks_run_until(news.until);
        }
    })?;
    let rules = InProcess(engine.handle());
    let scheme = appearance::scheme(rules.view().appearance);
    let app = app.color_scheme(scheme).init(|| new_window(rules));
    let icon = TrayIcon::from_png(MENU_BAR_ICON)?.template(true);
    // Only `Quit` until #6 brings the full menu.
    let menu = TraySpec::new("embargo", "Embargo", icon)
        .tooltip("Embargo")
        .menu(vec![TrayItem::action(QUIT, "Quit Embargo")]);
    let _tray = Tray::new(menu, move |event| match event {
        TrayEvent::Activate { .. } => show_window(),
        TrayEvent::Menu(id) if id == QUIT => handle.quit(),
        _ => {}
    })?;
    // A click on a notice can also start Embargo, so this comes first.
    rune_notify::on_click(|click| {
        if click.id == UPDATED {
            open_page(WHATS_NEW);
        }
    });
    if engine.was_updated() {
        let title = concat!("Updated to ", env!("CARGO_PKG_VERSION"));
        rune_notify::post(&Notification::new(UPDATED, title).body("See what is new"));
    }
    app.run();
    Ok(())
}

/// The window asks the engine straight, not over the socket.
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
