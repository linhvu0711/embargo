//! The menu bar icon and the screens.

mod block_screen;

use block_screen::BlockScreen;
use embargo_core::Held;
use embargo_engine::Engine;
use embargo_mac::{BROWSERS, Blocker, Event, System};
use rune::{App, AppSpec, Cx, El, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, el};

const QUIT: &str = "quit";

/// The app has no window yet; #4 brings it.
struct NoWindow;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new(AppSpec::new(
        "Embargo",
        (480.0, 220.0),
        || NoWindow,
        |_: &NoWindow, _: &mut Cx<NoWindow>| -> El { el() },
    ))
    .windowless()
    .accessory()
    .keep_running();

    let screen = BlockScreen::add_to(&mut app);
    let handle = app.handle();
    let _blocker = Blocker::start(Held::fixed(), BROWSERS, move |event| match event {
        Event::Cover(cover) => screen.cover(cover),
        Event::Uncover => screen.uncover(),
        Event::PageShown { .. } => {}
    })?;
    let folder = embargo_engine::folder().ok_or("Embargo can't find the person's home folder.")?;
    let _engine = Engine::start(&folder, System)?;
    // Only `Quit` until #6 brings the full menu.
    let menu = TraySpec::new("embargo", "Embargo", icon())
        .tooltip("Embargo")
        .menu(vec![TrayItem::action(QUIT, "Quit Embargo")]);
    let _tray = Tray::new(menu, move |event| {
        if matches!(event, TrayEvent::Menu(id) if id == QUIT) {
            handle.quit();
        }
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
