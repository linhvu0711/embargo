//! What the screens draw. No rule about blocking is here: that is
//! `embargo-core`'s.

use embargo_core::{Appearance, FirstRun, Press, View};
use rune::{Icon, Pixels};

use crate::icons;
use crate::look::Tone;
use crate::time::{Moment, TimeOfDay, weekday};
use crate::view::Seen;

#[derive(Clone, Copy, PartialEq)]
pub struct ListId(pub u64);

impl ListId {
    /// Of a list that is not saved yet.
    pub const NEW: Self = Self(0);
}

#[derive(Clone, Copy, PartialEq)]
pub struct ScheduledId(pub u64);

impl ScheduledId {
    /// Of a block that is not saved yet.
    pub const NEW: Self = Self(0);
}

#[derive(Clone, Copy, PartialEq)]
pub struct BlockId(pub u64);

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

/// An app on this Mac, or on a list.
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: Option<Pixels>,
    /// On this Mac. One that is gone stays on its lists.
    pub here: bool,
}

/// From loose to strict.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Easy,
    Hard,
    Locked,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Hard, Self::Locked];

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Hard => "Hard",
            Self::Locked => "Locked",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Easy => "Take a break or stop whenever you like.",
            Self::Hard => "Wait 30 seconds first. The wait doubles after each break.",
            Self::Locked => "No breaks, and you can’t stop it early.",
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
    /// When its hours start next, also when it is off.
    pub next: Option<Moment>,
}

impl Scheduled {
    /// When it runs, if it starts on this day.
    pub fn run(&self, day: i64) -> Option<Span> {
        self.days[weekday(day)].then(|| self.span(day))
    }

    /// From this day on, also when it is not one of its days.
    pub fn span(&self, day: i64) -> Span {
        let overnight = i64::from(self.end <= self.start);
        Span {
            from: Moment::new(day, self.start),
            until: Moment::new(day + overnight, self.end),
        }
    }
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
    pub pick: u32,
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

/// What the slider and the buttons on a block card do.
#[derive(Clone, Copy)]
pub enum Act {
    /// A length for the next break, in minutes.
    Pick(u32),
    Press(Press),
    /// To stop a Locked block with the emergency pass.
    AskPass,
}

/// Everything a screen shows.
#[derive(Default)]
pub struct Data {
    pub lists: Vec<List>,
    pub scheduled: Vec<Scheduled>,
    pub apps: Vec<App>,
    /// Embargo still looks for the apps on this Mac.
    pub looking: bool,
    pub now: Moment,
    pub running: Vec<Running>,
    /// The scheduled block that starts next, and when.
    pub next: Option<(ScheduledId, Moment)>,
    /// The emergency pass is not used yet.
    pub pass: bool,
    /// When a used pass comes back, or would if the person used it now.
    pub next_pass: Moment,
    /// When Embargo can quit, while a block on Hard or Locked runs.
    pub quit_after: Option<Moment>,
    pub appearance: Appearance,
    /// Embargo opens again after a force-quit.
    pub come_back: bool,
    /// None once the person is through it.
    pub first_run: Option<FirstRun>,
    /// Why the last thing a person asked for was not done, and the running
    /// block it was about.
    pub refused: Option<(Option<BlockId>, String)>,
    pub seen: Seen,
}

impl Data {
    /// Takes over the answer to what a person asked, about this running block
    /// or about something else.
    pub(crate) fn take(&mut self, about: Option<BlockId>, answer: Result<View, String>) {
        self.refused = match answer {
            Ok(view) => {
                self.news(view);
                None
            }
            Err(words) => Some((about, words)),
        };
    }

    pub fn list(&self, id: ListId) -> Option<&List> {
        self.lists.iter().find(|list| list.id == id)
    }

    pub fn scheduled(&self, id: ScheduledId) -> Option<&Scheduled> {
        self.scheduled.iter().find(|block| block.id == id)
    }

    /// The scheduled blocks with this list.
    pub fn users(&self, list: ListId) -> impl Iterator<Item = &Scheduled> {
        self.scheduled
            .iter()
            .filter(move |block| block.list == list)
    }

    /// Takes over the apps on this Mac. One that is only on a list stays too.
    pub fn found(&mut self, here: Vec<embargo_core::App>) {
        let mut old = std::mem::take(&mut self.apps);
        for app in here {
            let known = old.iter().position(|known| known.id == app.id);
            self.apps.push(App {
                id: app.id,
                name: app.name,
                icon: known.and_then(|place| old.swap_remove(place).icon),
                here: true,
            });
        }
        old.retain(|app| {
            let item = Item::App(app.id.clone());
            self.lists.iter().any(|list| list.items.contains(&item))
        });
        self.apps
            .extend(old.into_iter().map(|app| App { here: false, ..app }));
        self.looking = false;
    }

    /// The bundle IDs of the apps whose icon is still to come.
    pub fn without_icons(&self) -> Vec<String> {
        let bare = self.apps.iter().filter(|app| app.icon.is_none());
        bare.map(|app| app.id.clone()).collect()
    }

    pub fn add_icons(&mut self, icons: Vec<(String, Pixels)>) {
        for (id, icon) in icons {
            if let Some(app) = self.apps.iter_mut().find(|app| app.id == id) {
                app.icon = Some(icon);
            }
        }
    }

    /// The name of an app, or the address of a site.
    pub fn name<'a>(&'a self, item: &'a Item) -> &'a str {
        match item {
            Item::App(id) => {
                let app = self.apps.iter().find(|app| app.id == *id);
                app.map_or(id, |app| &app.name)
            }
            Item::Site(address) => address,
        }
    }

    /// The blocks on Hard or Locked that hold this list: nothing may go
    /// out of it.
    pub fn holders(&self, list: ListId) -> impl Iterator<Item = &Running> {
        self.strict().filter(move |block| block.list == list)
    }

    /// The block on Hard or Locked that this scheduled block started: it may
    /// only get stricter.
    pub fn holder(&self, scheduled: ScheduledId) -> Option<&Running> {
        self.strict()
            .find(|block| block.scheduled == Some(scheduled))
    }

    fn strict(&self) -> impl Iterator<Item = &Running> {
        self.running
            .iter()
            .filter(|block| embargo_core::Level::from(block.level).holds())
    }
}
