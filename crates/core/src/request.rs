//! What can be asked of Embargo, and what it answers.
//!
//! A request holds text as a person typed it. The rules read it, so the
//! command, the window and the AI tools all refuse the same things.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::{BlockId, List, Running, When};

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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub running: Vec<Running>,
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
    BadLevel,
    BadLength,
    BadBreak,
    NothingRuns,
    NoSuchBlock(String),
    /// More than one block can be meant.
    WhichBlock(Vec<(BlockId, String)>),
    NoBreak(String),
    Locked {
        name: String,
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
            Self::NoSuchList(text) => {
                write!(f, "No list \"{text}\". See them with: embargo list show")
            }
            Self::BadLevel => f.write_str("The level is easy, hard or locked."),
            Self::BadLength => {
                f.write_str("The length is 5 minutes to 24 hours, such as 25m, 2h or 1h30m.")
            }
            Self::BadBreak => f.write_str("A break is 5, 10, 15, 20, 25 or 30 minutes."),
            Self::NothingRuns => f.write_str(
                "No block is running. Start one with: embargo start <LIST> <LENGTH> <LEVEL>",
            ),
            Self::NoSuchBlock(text) => write!(
                f,
                "No running block \"{text}\". See them with: embargo status"
            ),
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
            Self::NotSaved => f.write_str("Embargo couldn't save, so nothing changed."),
        }
    }
}

impl core::error::Error for Refusal {}
