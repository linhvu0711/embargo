//! The `embargo` command in Terminal: where it is, and whether it is there.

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
