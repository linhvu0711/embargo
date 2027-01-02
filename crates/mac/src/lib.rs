//! Sees and blocks apps and sites on a Mac.

pub mod apple_events;
mod apps;
mod block_page;
mod boot;
mod browsers;
mod clicks;
pub mod command_link;
mod displays;
mod front;
mod icon;
mod open;
pub mod permission;
mod permits;
mod system;
mod updates;
mod wake;
mod watcher;
mod windows;

use std::io;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use embargo_core::{Held, Why};

pub use boot::boot_id;
pub use browsers::{BROWSERS, Browser, Tabs};
pub use clicks::on_click_beside;
pub use displays::{display_of, place_of_icon};
pub use front::{come_to_front, is_in_front};
pub use icon::{Icon, app_icon};
pub use open::{NO_WINDOW, open_app};
pub use permits::{allow, browsers_here, open_browser};
pub use system::{System, installed_apps};
pub use updates::{Updates, open_page, start_is_quiet};
pub use watcher::{is_kept_closed, open_login_items, start_watcher};
pub use windows::Windows;

use block_page::BlockPage;
pub use block_page::{Page, PageFiles, Swapped};
use wake::Wake;

/// What happened.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Cover(Cover),
    Uncover,
    /// A browser painted a block page.
    PageShown {
        /// The block page's own address, one per swap.
        address: String,
        at: Instant,
    },
}

/// One block screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    /// The app's name as the person knows it.
    pub app: String,
    /// Its bundle ID.
    pub id: String,
    pub why: Why,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// The app is gone from this display, and the block screen is in its middle.
    Middle(Rect),
    /// Over the windows of an app that stays on screen.
    Over(Rect),
}

/// Points from the top left of the main screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    fn has(self, (x, y): (f64, f64)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    /// How large the part is that both have.
    fn shared(self, other: Rect) -> f64 {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    /// The smallest one that holds both.
    fn around(self, other: Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }
}

/// What is blocked now. Every round reads it again.
type Shared = Arc<Mutex<Arc<Held>>>;

/// The app that the person goes back to, until the next round shows it.
type Opened = Arc<Mutex<Option<String>>>;

/// Blocks for as long as the process runs.
pub struct Blocker {
    held: Shared,
    opened: Opened,
    wake: Arc<Wake>,
    page: BlockPage,
}

impl Blocker {
    /// Blocks nothing yet. `on_event` is called from the blocker's own
    /// threads.
    pub fn start(
        browsers: &'static [Browser],
        files: &'static PageFiles,
        page: impl Page,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> io::Result<Blocker> {
        let on_event: apps::OnEvent = Arc::new(on_event);
        let on_page = on_event.clone();
        let page = BlockPage::start(files, page, move |address, at| {
            on_page(Event::PageShown { address, at });
        })?;
        let held = Shared::default();
        let opened = Opened::default();
        let wake = Arc::new(Wake::default());
        apps::watch(
            held.clone(),
            opened.clone(),
            wake.clone(),
            browsers,
            page.clone(),
            on_event,
        )?;
        Ok(Blocker {
            held,
            opened,
            wake,
            page,
        })
    }

    /// Blocks this from now on, and nothing else.
    pub fn block(&self, held: Held) {
        let mut now = self.held.lock().unwrap();
        if **now == held {
            return;
        }
        *now = Arc::new(held);
        drop(now);
        self.wake.news();
    }

    /// What the block pages show is not what it was.
    pub fn page_news(&self) {
        self.page.news();
    }

    /// Brings back the app with this bundle ID, once it is not blocked. The
    /// watcher does it, so that it does not hide the app again.
    pub fn open(&self, id: String) {
        *self.opened.lock().unwrap() = Some(id);
        self.wake.news();
    }
}
