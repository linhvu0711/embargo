//! The menu bar icon, the window and the block screen.

mod block_screen;

use std::sync::OnceLock;

use block_screen::BlockScreen;
use embargo_app::appearance::Saved;
use embargo_app::window::{self, Window};
use embargo_engine::Engine;
use embargo_mac::{BROWSERS, Blocker, Event, System};
use rune::{App, AppHandle, Chrome, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

const QUIT: &str = "quit";
/// Starts Embargo with no window, as the `embargo` command does.
const NO_WINDOW: &str = "--no-window";
/// Embargo's own folder, in the home folder.
const FOLDER: &str = "Library/Application Support/Embargo";

/// `on_reopen` takes a plain function, which holds no handle of its own.
static WINDOW: OnceLock<AppHandle<Window>> = OnceLock::new();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let quiet = std::env::args().any(|argument| argument == NO_WINDOW);
    let home = std::env::home_dir().ok_or("This person has no home folder.")?;
    let saved = Saved::new(home.join(FOLDER));
    let scheme = saved.read().scheme();
    let mut app = App::new_with(window::spec(), || Window::with_saved(saved))
        // Rune reads the arguments too, and `--no-window` is not one of its own.
        .args([])
        .chrome(Chrome {
            traffic_lights: Some((17.0, 17.0)),
            drag_regions: true,
            ..Chrome::DEFAULT
        })
        .color_scheme(scheme)
        .windowless_if(move |why| quiet || why.is_login_item())
        .accessory()
        .keep_running()
        .release_gpu_when_closed()
        .on_reopen(|_, _, _| {
            WINDOW.get().map(AppHandle::open);
            true
        });

    let screen = BlockScreen::add_to(&mut app);
    let handle = WINDOW.get_or_init(|| app.handle());
    let blocker = Blocker::start(BROWSERS, move |event| match event {
        Event::Cover(cover) => screen.cover(cover),
        Event::Uncover => screen.uncover(),
        Event::PageShown { .. } => {}
    })?;
    let folder = embargo_engine::folder().ok_or("Embargo can't find the person's home folder.")?;
    let _engine = Engine::start(&folder, System, move |held| blocker.block(held))?;
    // Only `Quit` until #6 brings the full menu.
    let menu = TraySpec::new("embargo", "Embargo", icon())
        .tooltip("Embargo")
        .menu(vec![TrayItem::action(QUIT, "Quit Embargo")]);
    let _tray = Tray::new(menu, move |event| match event {
        TrayEvent::Activate { .. } => handle.open(),
        TrayEvent::Menu(id) if id == QUIT => handle.quit(),
        _ => {}
    })?;
    app.run();
    Ok(())
}

/// A circle with a bar, 22 points at twice the pixels. macOS colors a
/// template image to suit the menu bar. Drawn here until #4 brings the icon.
fn icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let middle = (SIZE as f32 - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 - middle, y as f32 - middle);
            let ring = 2.5 - (dx.hypot(dy) - 15.0).abs();
            let bar = (2.5 - dy.abs()).min(9.0 - dx.abs());
            let alpha = ring.max(bar).clamp(0.0, 1.0) * 255.0;
            pixels.extend([0, 0, 0, alpha.round() as u8]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(true)
}
