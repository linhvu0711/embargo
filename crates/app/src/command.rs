//! The `embargo` command in Terminal: where it is, and whether it is there.

use std::fs;
use std::path::Path;

/// The command inside the app. An update puts a new one in its place.
pub const PROGRAM: &str = "/Applications/Embargo.app/Contents/MacOS/embargo";
/// Leads to the program, from a folder where every Terminal window looks.
pub const LINK: &str = "/usr/local/bin/embargo";

#[derive(Default)]
pub enum Command {
    #[default]
    Missing,
    Installed,
    /// With the line that installs it, for Terminal.
    Failed(String),
    /// The link would lead nowhere.
    NotInApplications,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    Install,
    Remove,
}

pub(crate) fn is_in_applications() -> bool {
    Path::new(PROGRAM).exists()
}

pub(crate) fn is_installed() -> bool {
    fs::read_link(LINK).is_ok_and(|program| program == Path::new(PROGRAM))
}
