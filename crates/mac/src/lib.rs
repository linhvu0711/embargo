//! Sees and blocks apps and sites on a Mac.

pub mod apple_events;
mod apps;
mod block_page;
mod browsers;
mod windows;

use std::io;
use std::sync::Arc;

use embargo_core::{Blocklist, Why};

pub use browsers::{BROWSERS, Browser, Tabs};

use block_page::BlockPage;

/// What the screens must show.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Cover(Cover),
    Uncover,
}

/// One block screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    /// The app's name as the person knows it.
    pub app: String,
    pub why: Why,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// The middle of the main screen.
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

/// Blocks for as long as the process runs.
pub struct Blocker {
    _private: (),
}

impl Blocker {
    /// `on_event` is called from the blocker's own threads.
    pub fn start(
        list: Blocklist,
        browsers: &'static [Browser],
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> io::Result<Blocker> {
        let page = BlockPage::start()?;
        apps::watch(list, browsers, page, Arc::new(on_event))?;
        Ok(Blocker { _private: () })
    }
}
