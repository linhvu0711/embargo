//! The menu bar icon, the window and the block screen.

mod block_screen;

use std::sync::OnceLock;
use std::thread;

use block_screen::BlockScreen;
use embargo_app::appearance::Saved;
use embargo_app::command::{Change, LINK, PROGRAM};
use embargo_app::sample;
use embargo_app::window::{self, Window};
use embargo_engine::Engine;
use embargo_mac::{
    BROWSERS, Blocker, Event, System, app_icon, come_to_front, command_link, is_in_front,
};
use rune::{App, AppHandle, Chrome, Pixels, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

const QUIT: &str = "quit";
/// Starts Embargo with no window, as the `embargo` command does.
const NO_WINDOW: &str = "--no-window";

/// 22 points at twice the pixels. macOS colors it to suit the menu bar.
const MENU_BAR_ICON: &[u8] = include_bytes!("../assets/menu-bar.png");

/// Twice the widest icon on a screen with two pixels a point.
const ICON_SIDE: u32 = 128;

/// `on_reopen` takes a plain function, which holds no handle of its own.
static WINDOW: OnceLock<AppHandle<Window>> = OnceLock::new();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let quiet = std::env::args().any(|argument| argument == NO_WINDOW);
    let folder = embargo_engine::folder().ok_or("Embargo can't find the person's home folder.")?;
    let saved = Saved::new(folder.clone());
    let scheme = saved.read().scheme();
    let init = || {
        let mut window = Window::new(sample::data(), Some(saved));
        window.change_command = Some(change_command);
        window
    };
    let mut app = App::new_with(window::spec(), init)
        // Rune reads the arguments too, and `--no-window` is not one of its own.
        .args([])
        .chrome(Chrome {
            traffic_lights: Some((17.0, 17.0)),
            drag_regions: true,
            ..Chrome::DEFAULT
        })
        .color_scheme(scheme)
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
                    read_icons();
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
    let _engine = Engine::start(&folder, System, move |held| blocker.block(held))?;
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
    app.run();
    Ok(())
}

fn show_window() {
    if let Some(window) = WINDOW.get() {
        come_to_front();
        window.open();
    }
}

/// Waits for the first window, so a start with no window reads none.
fn read_icons() {
    let Some(window) = WINDOW.get() else { return };
    let started = thread::Builder::new().name("app-icons".into()).spawn(|| {
        let icons: Vec<_> = sample::data()
            .apps
            .iter()
            .map(|app| app_icon(&app.id, ICON_SIDE))
            .map(|icon| icon.map(|icon| Pixels::from_rgba(icon.side, icon.side, icon.rgba)))
            .collect();
        window.update(|window, _| {
            for (app, icon) in window.data.apps.iter_mut().zip(icons) {
                app.icon = icon;
            }
        });
    });
    if let Err(error) = started {
        eprintln!("The apps show no icons: {error}");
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
