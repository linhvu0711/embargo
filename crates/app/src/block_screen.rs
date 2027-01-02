//! The panel with the block screen, which stands over all other windows.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use embargo_app::screen::{self, Leave, Screen, Shown};
use embargo_app::view::Rules;
use embargo_app::window::Window;
use embargo_core::View;
use embargo_mac::{Cover, Place, Rect, display_of, on_click_beside};
use rune::{App, OverlayHandle, OverlayPlacement};

use crate::{SCREEN, in_background, read_icons};

/// Twice the largest icon on the screen, for a display with two pixels a point.
const ICON_SIDE: u32 = 184;

/// Any thread can use it.
pub struct BlockScreen {
    panel: OverlayHandle<Screen>,
    /// A screen that no one sees needs no news. Only the thread of the screens
    /// changes this.
    up: AtomicBool,
    /// The display or the window that the panel was placed on last, and how
    /// large the panel was.
    placed: Mutex<Option<(Rect, (f32, f32))>>,
}

impl BlockScreen {
    /// `go` does what only the app around the screen can do.
    pub fn add_to(app: &mut App<Window>, rules: impl Rules + 'static, go: fn(Leave)) -> Self {
        // The panel gets only the clicks on itself.
        on_click_beside(|| {
            if let Some(screen) = SCREEN.get() {
                screen.dismiss();
            }
        });
        Self {
            panel: app.overlay(screen::spec(), Screen::of(rules, go)),
            up: AtomicBool::new(false),
            placed: Mutex::new(None),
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
            screen.show(shown, (place.width as f32, place.height as f32));
            self.place(place, screen.size());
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

    /// In the middle of this display or window.
    fn place(&self, over: Rect, (width, height): (f32, f32)) {
        // A small window gets a larger panel, and all of it stays in sight.
        let display = display_of(over);
        let right = display.x + display.width - f64::from(width);
        let bottom = display.y + display.height - f64::from(height);
        let x = over.x - (f64::from(width) - over.width) / 2.0;
        let y = over.y - (f64::from(height) - over.height) / 2.0;
        self.panel.set_placement(Some(OverlayPlacement::Rect {
            x: x.min(right).max(display.x) as f32,
            y: y.min(bottom).max(display.y) as f32,
            width,
            height,
        }));
        *self.placed.lock().unwrap() = Some((over, (width, height)));
    }

    /// The app is not hidden and not covered any more.
    pub fn uncover(&self) {
        self.panel.update(|screen, _| screen.uncovered());
    }

    pub fn show(&'static self, view: &View) {
        if self.up.load(Ordering::Relaxed) {
            let view = view.clone();
            self.panel.update(move |screen, _| {
                screen.news(view);
                // The card is another one with one block than with several.
                let placed = *self.placed.lock().unwrap();
                if let Some((over, size)) = placed
                    && size != screen.size()
                {
                    self.place(over, screen.size());
                }
            });
        }
    }

    fn dismiss(&self) {
        if self.up.load(Ordering::Relaxed) {
            self.panel.update(|screen, _| screen.dismiss());
        }
    }

    pub fn close(&self) {
        self.up.store(false, Ordering::Relaxed);
        self.panel.hide();
    }
}
