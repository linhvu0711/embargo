//! What can be asked of Embargo, and what it answers.
//!
//! A request holds text as a person typed it. The rules read it, so the
//! command, the window and the AI tools all refuse the same things.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::List;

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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Lists(Vec<List>),
    List(List),
}

/// Why nothing was done. Shown to the person as one line that says what to
/// fix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Refusal {
    NotASite(String),
    NoSuchApp(String),
    NoSuchList(String),
    /// The change couldn't be written to the disk.
    NotSaved,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASite(text) => write!(
                f,
                "\"{text}\" isn't a site's address. Type one like youtube.com."
            ),
            Self::NoSuchApp(text) => write!(
                f,
                "No app \"{text}\" on this Mac. Type its name as Finder shows it, or its bundle ID."
            ),
            Self::NoSuchList(text) => {
                write!(f, "No list \"{text}\". See them with: embargo list show")
            }
            Self::NotSaved => f.write_str("Embargo couldn't save, so nothing changed."),
        }
    }
}

impl core::error::Error for Refusal {}
