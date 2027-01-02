//! The panel with the block screen, which stands over all other windows.

use std::sync::atomic::{AtomicBool, Ordering};

use embargo_app::screen::{self, Leave, Screen, Shown};
use embargo_app::view::Rules;
use embargo_app::window::Window;
use embargo_core::View;
use embargo_mac::{Cover, Place, display_of};
use rune::{App, OverlayHandle, OverlayPlacement};

use crate::{in_background, read_icons};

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

    /// The thread that hides the apps calls this. The first picture of an icon
    /// can take seconds, so another thread draws it.
    pub fn cover(&'static self, cover: Cover) {
        let (covers, place) = match cover.place {
            Place::Middle(display) => (false, display),
            Place::Over(window) => (true, window),
        };
        let shown = Shown {
            app: cover.app,
            id: cover.id,
            why: cover.why,
            covers,
        };
        self.panel.update(move |screen, _| {
            let size = (place.width as f32, place.height as f32);
            let (width, height) = screen.show(shown, size);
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
            if let Some(id) = screen.without_icon() {
                in_background("screen-icon", move || {
                    let icons = read_icons(vec![id], ICON_SIDE);
                    self.panel.update(move |screen, _| screen.add_icons(icons));
                });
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
