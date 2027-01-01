//! What the screens draw. No rule about blocking is here: that is
//! `embargo-core`'s.

use rune::Pixels;

use crate::time::TimeOfDay;

#[derive(Clone, Copy, PartialEq)]
pub struct ListId(pub u32);

#[derive(Clone, Copy, PartialEq)]
pub struct ScheduledId(pub u32);

#[derive(Clone, PartialEq)]
pub enum Item {
    /// By its bundle ID.
    App(String),
    /// By its address, as `youtube.com`.
    Site(String),
}

pub struct List {
    pub id: ListId,
    pub name: String,
    pub items: Vec<Item>,
}

impl List {
    /// "3 apps, 5 sites"
    pub fn counts(&self) -> String {
        let apps = self
            .items
            .iter()
            .filter(|item| matches!(item, Item::App(_)))
            .count();
        let words: Vec<_> = [(apps, "app"), (self.items.len() - apps, "site")]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, word)| format!("{count} {word}{}", if count == 1 { "" } else { "s" }))
            .collect();
        if words.is_empty() {
            "Empty".into()
        } else {
            words.join(", ")
        }
    }
}

/// An app on this Mac.
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: Option<Pixels>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Level {
    Easy,
    Hard,
    Locked,
}

/// A block that starts by itself.
pub struct Scheduled {
    pub id: ScheduledId,
    pub name: String,
    pub list: ListId,
    /// From Monday on.
    pub days: [bool; 7],
    pub start: TimeOfDay,
    /// At or before `start`, it is on the next day.
    pub end: TimeOfDay,
    pub level: Level,
    pub on: bool,
}

/// Everything the window shows.
#[derive(Default)]
pub struct Data {
    pub lists: Vec<List>,
    pub scheduled: Vec<Scheduled>,
    pub apps: Vec<App>,
}
