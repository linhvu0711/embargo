//! What the screens draw. No rule about blocking is here: that is
//! `embargo-core`'s.

use rune::{Icon, Pixels};

use crate::icons;
use crate::look::Tone;
use crate::time::{Moment, TimeOfDay};

#[derive(Clone, Copy, PartialEq)]
pub struct ListId(pub u32);

#[derive(Clone, Copy, PartialEq)]
pub struct ScheduledId(pub u32);

#[derive(Clone, Copy, PartialEq)]
pub struct BlockId(pub u32);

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

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Hard => "Hard",
            Self::Locked => "Locked",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Self::Easy => &icons::EASY,
            Self::Hard => &icons::HARD,
            Self::Locked => &icons::LOCKED,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Easy => Tone::easy(),
            Self::Hard => Tone::hard(),
            Self::Locked => Tone::locked(),
        }
    }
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

/// A block that runs now.
pub struct Running {
    pub id: BlockId,
    pub name: String,
    pub list: ListId,
    /// The scheduled block that started it.
    pub scheduled: Option<ScheduledId>,
    pub level: Level,
    pub start: Moment,
    pub end: Moment,
    /// The length of the next break, in minutes.
    pub pick: u8,
    /// How long the next wait is, in seconds.
    pub wait: i64,
    pub step: Step,
    /// A wait can come during a break, so a break is not a step.
    pub on_break: Option<Span>,
}

#[derive(Clone, Copy)]
pub enum Step {
    Running,
    Waiting(Asked, Span),
    /// The wait is over, and the person has this long to choose.
    Ready(Asked, Span),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Asked {
    Break,
    Stop,
}

#[derive(Clone, Copy)]
pub struct Span {
    pub from: Moment,
    pub until: Moment,
}

impl Running {
    pub fn tone(&self) -> Tone {
        match self.on_break {
            Some(_) => Tone::on_break(),
            None => self.level.tone(),
        }
    }

    /// What the timer and the ring count down.
    pub fn span(&self) -> Span {
        match (self.step, self.on_break) {
            (Step::Waiting(_, span) | Step::Ready(_, span), _) => span,
            (Step::Running, Some(span)) => span,
            (Step::Running, None) => Span {
                from: self.start,
                until: self.end,
            },
        }
    }
}

/// What the buttons on a block card ask for.
#[derive(Clone, Copy)]
pub enum Act {
    /// A length for the next break, in minutes.
    Pick(u8),
    Ask(Asked),
    /// Back to the block, or to the break.
    Keep,
    TakeBreak,
    EndBreak,
    Stop,
}

/// Everything the window shows.
#[derive(Default)]
pub struct Data {
    pub lists: Vec<List>,
    pub scheduled: Vec<Scheduled>,
    /// None while Embargo still looks for them.
    pub apps: Vec<App>,
    pub now: Moment,
    pub running: Vec<Running>,
    /// The emergency pass is not used yet.
    pub pass: bool,
    /// When a used pass comes back.
    pub next_pass: Moment,
}

impl Data {
    pub fn list(&self, id: ListId) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }
}
