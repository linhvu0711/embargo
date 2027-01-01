//! What can be asked of Embargo, and what it answers.
//!
//! A request holds text as a person typed it. The rules read it, so the
//! command, the window and the AI tools all refuse the same things.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::{List, Running};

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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Lists(Vec<List>),
    List(List),
    /// The name of what is gone.
    Deleted(String),
    Status(Status),
    Started(Running),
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
            Self::NotSaved => f.write_str("Embargo couldn't save, so nothing changed."),
        }
    }
}

impl core::error::Error for Refusal {}
