//! One running block.

use alloc::string::String;
use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{ListId, Refusal, Timestamp, When};

/// Shown by `embargo status`, for two blocks that share a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockId(pub(crate) u64);

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// How hard a block is to get out of. The later ones are harder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Stops at once.
    Easy,
    /// Stops after a wait.
    Hard,
    /// Has no breaks and no early stop.
    Locked,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Easy => "Easy",
            Self::Hard => "Hard",
            Self::Locked => "Locked",
        })
    }
}

impl FromStr for Level {
    type Err = Refusal;

    fn from_str(text: &str) -> Result<Self, Refusal> {
        match text.trim().to_ascii_lowercase().as_str() {
            "easy" => Ok(Self::Easy),
            "hard" => Ok(Self::Hard),
            "locked" => Ok(Self::Locked),
            _ => Err(Refusal::BadLevel),
        }
    }
}

/// How long an instant block runs, in minutes: 5 minutes to 24 hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Length(u16);

impl Length {
    pub(crate) fn seconds(self) -> i64 {
        i64::from(self.0) * 60
    }
}

impl FromStr for Length {
    type Err = Refusal;

    /// Takes `25m`, `2h` or `1h30m`.
    fn from_str(text: &str) -> Result<Self, Refusal> {
        let text = text.replace(' ', "").to_ascii_lowercase();
        let (hours, minutes) = match text.split_once('h') {
            Some((hours, "")) => (hours, "0"),
            Some((hours, rest)) => (hours, rest.strip_suffix('m').unwrap_or_default()),
            None => ("0", text.strip_suffix('m').unwrap_or_default()),
        };
        let number = |text: &str| text.parse::<u16>().ok();
        number(hours)
            .and_then(|hours| hours.checked_mul(60)?.checked_add(number(minutes)?))
            .filter(|minutes| (5..=24 * 60).contains(minutes))
            .map(Self)
            .ok_or(Refusal::BadLength)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Block {
    pub(crate) id: BlockId,
    pub(crate) of: Source,
    /// A moment on the clock, so sleep and a restart change nothing.
    pub(crate) ends: Timestamp,
}

/// What a block was made from. It names its list and never copies it, so a
/// change to the list counts at once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Source {
    Instant { list: ListId, level: Level },
}

/// A running block as the person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Running {
    pub id: BlockId,
    pub name: String,
    pub level: Level,
    pub seconds_left: i64,
    pub until: When,
}
