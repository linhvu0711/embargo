//! What Embargo knows about a newer version of itself.

use alloc::string::String;

use crate::When;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    /// Nobody asked yet.
    #[default]
    Unknown,
    UpToDate,
    Checking,
    /// A newer version is there.
    Ready {
        version: String,
        /// It installs when the last block ends. `None` when it doesn't
        /// install by itself.
        until: Option<When>,
    },
    Failed(Failed),
}

/// What went wrong, with the version it was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    Check,
    Download(String),
    Install(String),
}
