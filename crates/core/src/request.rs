//! What can be asked of Embargo, and what it answers.
//!
//! A request holds text as a person typed it. The rules read it, so the
//! command, the window and the AI tools all refuse the same things.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    BlockId, FirstRun, FirstStep, Level, List, ListHold, ListId, Running, Scheduled, ScheduledHold,
    ScheduledId, TimeOfDay, Timestamp, When,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Request {
    Lists,
    ShowList {
        list: String,
    },
    NewList {
        name: String,
        apps: Vec<String>,
        sites: Vec<String>,
    },
    ChangeList {
        list: String,
        name: Option<String>,
        add_apps: Vec<String>,
        add_sites: Vec<String>,
        remove_apps: Vec<String>,
        remove_sites: Vec<String>,
    },
    DeleteList {
        list: String,
    },
    Status,
    Start {
        list: String,
        length: String,
        level: String,
    },
    /// `block` is a name or a number. None is needed while one block runs.
    Break {
        minutes: u32,
        block: Option<String>,
    },
    EndBreak {
        block: Option<String>,
    },
    Stop {
        block: Option<String>,
    },
    ScheduledBlocks,
    ShowScheduled {
        block: String,
    },
    NewScheduled {
        name: String,
        list: String,
        days: Option<String>,
        start: String,
        end: String,
        level: String,
    },
    ChangeScheduled {
        block: String,
        name: Option<String>,
        list: Option<String>,
        days: Option<String>,
        start: Option<String>,
        end: Option<String>,
        level: Option<String>,
    },
    SwitchScheduled {
        block: String,
        on: bool,
    },
    DeleteScheduled {
        block: String,
    },
    /// What a screen sends for a button on a block's card. A name could be
    /// the number of another block, so it says which one by its ID alone.
    Press {
        block: BlockId,
        press: Press,
    },
    Appearance(Appearance),
    /// Whether Embargo opens again after a force-quit.
    ComeBack(bool),
    /// What the person filled in on the first run, without going on.
    KeepFirstRun {
        name: String,
        left_out: Vec<String>,
        added_apps: Vec<String>,
        added_sites: Vec<String>,
    },
    /// Makes the first list, or changes it when the person came back to it.
    FirstList(Choice),
    FirstStep(FirstStep),
}

/// What a person wants in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub name: String,
    /// Bundle IDs.
    pub apps: Vec<String>,
    pub sites: Vec<String>,
}

/// What changes a list, and leaves the rest of it as it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Edits {
    pub name: Option<String>,
    pub add_apps: Vec<String>,
    pub add_sites: Vec<String>,
    pub remove_apps: Vec<String>,
    pub remove_sites: Vec<String>,
}

impl Edits {
    pub fn between(old: &Choice, new: &Choice) -> Self {
        let only_in = |items: &[String], others: &[String]| {
            let here = |item: &&String| !others.contains(item);
            items.iter().filter(here).cloned().collect()
        };
        Self {
            name: (new.name != old.name).then(|| new.name.clone()),
            add_apps: only_in(&new.apps, &old.apps),
            add_sites: only_in(&new.sites, &old.sites),
            remove_apps: only_in(&old.apps, &new.apps),
            remove_sites: only_in(&old.sites, &new.sites),
        }
    }
}

/// What a person can do to a running block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Press {
    /// For this many minutes.
    Break(u32),
    EndBreak,
    Stop,
    /// Takes back what the person asked for, and leaves a break as it is.
    KeepGoing,
}

/// How Embargo looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// As the Mac looks.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Lists(Vec<List>),
    List(List),
    /// The name of what is gone.
    Deleted(String),
    Status(Status),
    Started(Running),
    /// Nothing was done yet: the same request works after the wait.
    Wait {
        name: String,
        seconds: i64,
    },
    OnBreak {
        name: String,
        until: When,
    },
    BreakEnded(String),
    Stopped(String),
    ScheduledBlocks(Vec<Scheduled>),
    ScheduledBlock(Scheduled),
    /// For what a screen alone asks.
    Done,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub running: Vec<Running>,
    pub next: Option<Next>,
    /// Filled in by the engine, which reads the file.
    pub damaged: Option<Damaged>,
}

/// Everything the screens show, at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub now: When,
    /// In days since 1970.
    pub today: i64,
    pub lists: Vec<List>,
    pub scheduled: Vec<Scheduled>,
    pub running: Vec<Running>,
    /// The scheduled block that starts next, and when.
    pub next: Option<(ScheduledId, When)>,
    /// When the next emergency pass comes, once this one is used.
    pub next_pass: Option<When>,
    /// When Embargo can quit, while a block on Hard or Locked runs.
    pub quit_after: Option<When>,
    /// The lists that a block on Hard or Locked holds.
    pub held_lists: Vec<(ListId, ListHold)>,
    /// The scheduled blocks that run on Hard or Locked.
    pub held_scheduled: Vec<(ScheduledId, ScheduledHold)>,
    pub appearance: Appearance,
    /// Whether Embargo opens again after a force-quit.
    pub come_back: bool,
    /// None once the person is through it.
    pub first_run: Option<FirstRun>,
}

/// What a person can't get to.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Its bundle ID.
    App(String),
    /// The address of a page.
    Page(String),
    /// A browser that can't show its pages to Embargo.
    Browser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Access {
    Blocked,
    /// Each block that has it is on a break.
    OnBreak,
    /// No block has it.
    Over,
}

/// The running blocks that have a target on their lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Holding {
    pub blocks: Vec<BlockId>,
    pub access: Access,
}

impl Holding {
    /// From each block that has the target, and whether it is on a break.
    pub fn new(blocks: impl IntoIterator<Item = (BlockId, bool)>) -> Self {
        let (blocks, on_break): (Vec<_>, Vec<_>) = blocks.into_iter().unzip();
        let access = if blocks.is_empty() {
            Access::Over
        } else if on_break.iter().all(|on_break| *on_break) {
            Access::OnBreak
        } else {
            Access::Blocked
        };
        Self { blocks, access }
    }
}

impl View {
    /// The same, but for the time of day and what counts down. Two of these
    /// differ when more than the time changed.
    pub fn without_time(&self) -> Self {
        let mut view = self.clone();
        view.now.at = Timestamp(0);
        view.now.time = TimeOfDay::at_minute(0);
        for block in &mut view.running {
            block.seconds_left = 0;
        }
        view
    }

    pub fn holding(&self, target: &Target) -> Holding {
        let has = |block: &&Running| {
            let list = self.lists.iter().find(|list| list.id == block.list);
            let held = list.map(List::held).unwrap_or_default();
            match target {
                Target::App(id) => held.blocks_app(id),
                Target::Page(address) => held.site(address).is_some(),
                Target::Browser => !held.sites.is_empty(),
            }
        };
        let blocks = self.running.iter().filter(has);
        Holding::new(blocks.map(|block| (block.id, block.break_until.is_some())))
    }
}

/// The saved file couldn't be read when Embargo started.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Damaged {
    /// The name that the file has now.
    pub kept_as: String,
    /// Whether Embargo went on with the last good copy. If not, it started
    /// empty.
    pub had_copy: bool,
}

/// What the person hears of a little before it happens.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    BlockSoon {
        name: String,
        /// The name of its list.
        list: String,
        level: Level,
        until: When,
    },
    /// With the name of the block that goes on.
    BreakEnds { name: String },
}

/// The scheduled block that starts next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Next {
    pub name: String,
    pub starts: When,
}

/// Why nothing was done. Shown to the person as one line that says what to
/// fix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Refusal {
    NoName,
    NameTaken(String),
    NoItems,
    NotASite(String),
    NoSuchApp(String),
    /// The Mac can't be used without this app, or it is Embargo.
    CantBlock(String),
    NoSuchList(String),
    NotOnList {
        item: String,
        list: String,
    },
    ListInUse {
        list: String,
        by: Vec<String>,
    },
    NoSuchScheduled(String),
    NoDay,
    BadDays(String),
    BadTime(String),
    SameTime(TimeOfDay),
    BadLevel(String),
    BadLength(String),
    BadBreak(u32),
    NothingRuns,
    NoSuchBlock(String),
    /// More than one block can be meant.
    WhichBlock(Vec<(BlockId, String)>),
    NoBreak(String),
    Locked {
        name: String,
        until: When,
    },
    NoLocked,
    /// The emergency pass was used less than 7 days ago.
    PassUsed {
        again: When,
    },
    /// The change would make a running Hard or Locked block weaker.
    OnlyStricter {
        name: String,
        level: Level,
        until: When,
    },
    /// The change couldn't be written to the disk.
    NotSaved,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoName => f.write_str("Give it a name."),
            Self::NameTaken(name) => write!(f, "{name} is there already. Pick another name."),
            Self::NoItems => f.write_str("Add at least one app or site."),
            Self::NotASite(text) => write!(
                f,
                "\"{text}\" isn't a site's address. Type one like youtube.com."
            ),
            Self::NoSuchApp(text) => write!(
                f,
                "No app \"{text}\" on this Mac. Type its name as Finder shows it, or its bundle ID."
            ),
            Self::CantBlock(name) if name == "Embargo" => f.write_str("Embargo can't be blocked."),
            Self::CantBlock(name) => {
                write!(f, "{name} can't be blocked. You need it to use your Mac.")
            }
            Self::NotOnList { item, list } => write!(f, "\"{item}\" isn't on {list}."),
            Self::NoSuchList(text) => write!(f, "No list \"{text}\"."),
            Self::ListInUse { list, by } => {
                let (uses, them) = match by.len() {
                    1 => ("uses", "it"),
                    _ => ("use", "them"),
                };
                write!(
                    f,
                    "{} {uses} {list}. Give {them} another list or delete {them} first.",
                    by.join(" and ")
                )
            }
            Self::NoSuchScheduled(text) => write!(f, "No scheduled block \"{text}\"."),
            Self::NoDay => f.write_str("Pick at least one day."),
            Self::BadDays(text) => write!(
                f,
                "\"{text}\" isn't a set of days. Type weekdays, weekends, every-day, \
                 or days such as mon,wed,fri."
            ),
            Self::BadTime(text) => {
                write!(f, "\"{text}\" isn't a time of day. Type one like 09:30.")
            }
            Self::SameTime(time) => {
                write!(f, "Start and end are both {time}. Pick another end.")
            }
            Self::BadLevel(text) => {
                write!(f, "\"{text}\" isn't a level. Type easy, hard or locked.")
            }
            Self::BadLength(text) => write!(
                f,
                "\"{text}\" isn't a length. Type 5 minutes to 24 hours, such as 25m, 2h or 1h30m."
            ),
            Self::BadBreak(minutes) => write!(
                f,
                "A break can't last {minutes} minutes. Pick 5, 10, 15, 20, 25 or 30."
            ),
            Self::NothingRuns => f.write_str("No block is running."),
            Self::NoSuchBlock(text) => write!(f, "No running block \"{text}\"."),
            Self::WhichBlock(blocks) => {
                f.write_str("More than one block is running. Add the number of one:")?;
                for (n, (id, name)) in blocks.iter().enumerate() {
                    let comma = if n == 0 { "" } else { "," };
                    write!(f, "{comma} {id} for {name}")?;
                }
                f.write_str(".")
            }
            Self::NoBreak(name) => write!(f, "{name} isn't on a break."),
            Self::Locked { name, until } => write!(
                f,
                "{name} is Locked until {until}. Only the emergency pass ends it, \
                 and that is only in the Embargo app."
            ),
            Self::NoLocked => f.write_str("No Locked block is running."),
            Self::PassUsed { again } => {
                write!(f, "The emergency pass was used. Next one: {again}.")
            }
            Self::OnlyStricter { name, level, until } => write!(
                f,
                "{name} runs on {level} until {until}. \
                 Until then it and its list can only get stricter."
            ),
            Self::NotSaved => f.write_str("Embargo couldn't save, so nothing changed."),
        }
    }
}

impl core::error::Error for Refusal {}
