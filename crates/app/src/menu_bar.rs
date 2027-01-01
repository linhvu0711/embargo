//! The icon in the menu bar, and the menu that hangs under it.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use embargo_app::menu::{self, Go, Menu};
use embargo_app::view::Rules;
use embargo_app::window::Window;
use embargo_core::View;
use embargo_mac::place_of_icon;
use rune::{App, OverlayHandle, OverlayPlacement, Tray, TrayError, TrayEvent, TrayIcon, TraySpec};

use crate::{ICON_SIDE, in_background, read_icons};

/// 22 points at twice the pixels. macOS colors them to suit the menu bar.
const MARK: &[u8] = include_bytes!("../assets/menu-bar.png");
const CUP: &[u8] = include_bytes!("../assets/menu-bar-cup.png");
/// The menu stays this far from the sides of the display.
const EDGE: f64 = 8.0;
/// How far the menu reaches past the right side of the icon.
const PAST_ICON: f64 = 60.0;
/// A click on the icon takes the keys from an open menu, which closes it. The
/// same click must not open it again.
const SAME_CLICK: Duration = Duration::from_millis(400);

/// What goes on in the menu bar. Any thread can use it.
pub struct MenuBar {
    tray: OnceLock<Tray>,
    menu: OverlayHandle<Menu>,
    open: Mutex<Open>,
    shown: Mutex<(bool, String)>,
}

enum Open {
    Yes,
    /// No, since this moment.
    No(Option<Instant>),
}

impl MenuBar {
    pub fn add_to(app: &mut App<Window>) -> Self {
        Self {
            tray: OnceLock::new(),
            menu: app.overlay(menu::spec(), Menu::new(Default::default())),
            open: Mutex::new(Open::No(None)),
            shown: Mutex::default(),
        }
    }

    /// Shows the icon. `go` does what only the app around the menu can do.
    pub fn start(
        &'static self,
        rules: impl Rules + Send + 'static,
        go: fn(Go),
    ) -> Result<(), TrayError> {
        self.menu.update(move |menu, _| *menu = Menu::of(rules, go));
        let spec = TraySpec::new("embargo", "Embargo", icon(false)?).tooltip("Embargo");
        let tray = Tray::new(spec, |event| {
            if let TrayEvent::Activate { .. } = event {
                self.press();
            }
        })?;
        self.tray.get_or_init(|| tray);
        Ok(())
    }

    /// Shows the time that is left.
    pub fn show(&self, view: &View) {
        let Some(tray) = self.tray.get() else {
            return;
        };
        let now = menu::in_bar(view);
        let mut shown = self.shown.lock().unwrap();
        if now.0 != shown.0
            && let Ok(icon) = icon(now.0)
        {
            // Nothing else can go wrong with a picture of our own.
            let _ = tray.set_icon(icon);
        }
        if now.1 != shown.1 {
            tray.set_title(now.1.as_str());
        }
        *shown = now;
    }

    pub fn close(&self) {
        let now = Open::No(Some(Instant::now()));
        let mut open = self.open.lock().unwrap();
        if let Open::No(_) = *open {
            return;
        }
        *open = now;
        drop(open);
        self.menu.hide();
        self.highlight(false);
    }

    fn press(&'static self) {
        let closed = match *self.open.lock().unwrap() {
            Open::Yes => None,
            Open::No(since) => Some(since),
        };
        match closed {
            None => self.close(),
            Some(Some(since)) if since.elapsed() < SAME_CLICK => {}
            Some(_) => self.open(),
        }
    }

    fn open(&'static self) {
        let pixels = self.tray.get().and_then(Tray::rect);
        let Some((icon, display)) = pixels.and_then(place_of_icon) else {
            return;
        };
        let (side, panel) = (f64::from(menu::MARGIN), f64::from(menu::PANEL_WIDTH));
        let width = panel - 2.0 * side;
        let last = display.x + display.width - EDGE - width;
        let x = (icon.x + icon.width + PAST_ICON - width).min(last);
        let x = x.max(display.x + EDGE);
        self.menu.set_placement(Some(OverlayPlacement::Rect {
            x: (x - side) as f32,
            y: (icon.y + icon.height) as f32,
            width: menu::PANEL_WIDTH,
            height: 0.0,
        }));
        self.menu.update(move |menu, _| {
            menu.open(display.height as f32);
            let ids = menu.data.without_icons();
            in_background("menu-icons", move || {
                let icons = read_icons(ids, ICON_SIDE);
                self.menu.update(move |menu, _| menu.data.add_icons(icons));
            });
        });
        *self.open.lock().unwrap() = Open::Yes;
        self.menu.show();
        self.menu.request_keys();
        self.highlight(true);
    }

    fn highlight(&self, on: bool) {
        if let Some(tray) = self.tray.get() {
            tray.set_highlighted(on);
        }
    }
}

fn icon(on_break: bool) -> Result<TrayIcon, TrayError> {
    let picture = if on_break { CUP } else { MARK };
    Ok(TrayIcon::from_png(picture)?.template(true))
}
