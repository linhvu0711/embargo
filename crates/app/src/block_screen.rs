//! The panel with the block screen, which stands over all other windows.

use std::sync::atomic::{AtomicBool, Ordering};

use embargo_app::screen::{self, Leave, Screen, Shown};
use embargo_app::view::Rules;
use embargo_app::window::Window;
use embargo_core::View;
use embargo_mac::{Cover, Place, app_icon, display_of};
use rune::{App, OverlayHandle, OverlayPlacement, Pixels};

/// Twice the largest icon on the screen, for a display with two pixels a point.
const ICON_SIDE: u32 = 184;

/// Any thread can use it.
pub struct BlockScreen {
    panel: OverlayHandle<Screen>,
    /// A screen that no one sees needs no news. Only the thread of the screens
    /// changes this.
    up: AtomicBool,
}

impl BlockScreen {
    /// `go` does what only the app around the screen can do.
    pub fn add_to(app: &mut App<Window>, rules: impl Rules + 'static, go: fn(Leave)) -> Self {
        Self {
            panel: app.overlay(screen::spec(), Screen::of(rules, go)),
            up: AtomicBool::new(false),
        }
    }

    pub fn cover(&'static self, cover: Cover) {
        let (covers, place) = match cover.place {
            Place::Middle(display) => (false, display),
            Place::Over(window) => (true, window),
        };
        let icon = app_icon(&cover.id, ICON_SIDE)
            .map(|icon| Pixels::from_rgba(icon.side, icon.side, icon.rgba));
        let shown = Shown {
            app: cover.app,
            id: cover.id,
            why: cover.why,
            covers,
        };
        self.panel.update(move |screen, _| {
            let size = (place.width as f32, place.height as f32);
            let (width, height) = screen.show(shown, icon, size);
            // A small window gets a larger panel, and all of it stays in sight.
            let display = display_of(place);
            let right = display.x + display.width - f64::from(width);
            let bottom = display.y + display.height - f64::from(height);
            let x = place.x - (f64::from(width) - place.width) / 2.0;
            let y = place.y - (f64::from(height) - place.height) / 2.0;
            self.panel.set_placement(Some(OverlayPlacement::Rect {
                x: x.min(right).max(display.x) as f32,
                y: y.min(bottom).max(display.y) as f32,
                width,
                height,
            }));
            self.up.store(true, Ordering::Relaxed);
            self.panel.show();
            if !covers {
                self.panel.request_keys();
            }
        });
    }

    /// The app is not hidden and not covered any more.
    pub fn uncover(&self) {
        self.panel.update(|screen, _| screen.uncovered());
    }

    pub fn show(&self, view: &View) {
        if self.up.load(Ordering::Relaxed) {
            let view = view.clone();
            self.panel.update(move |screen, _| screen.news(view));
        }
    }

    pub fn close(&self) {
        self.up.store(false, Ordering::Relaxed);
        self.panel.hide();
    }
}
