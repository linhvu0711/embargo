//! One running block.

use alloc::string::String;
use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::scheduled::ScheduledId;
use crate::{ListId, Refusal, Timestamp, When};

/// Shown by `embargo status`, for two blocks that share a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockId(pub u64);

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

impl Level {
    /// Whether a running block on this level takes only stricter changes.
    pub fn holds(self) -> bool {
        self > Self::Easy
    }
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
            _ => Err(Refusal::BadLevel(text.into())),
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
        let short = text.replace(' ', "").to_ascii_lowercase();
        let (hours, minutes) = match short.split_once('h') {
            Some((hours, "")) => (hours, "0"),
            Some((hours, rest)) => (hours, rest.strip_suffix('m').unwrap_or_default()),
            None => ("0", short.strip_suffix('m').unwrap_or_default()),
        };
        let number = |text: &str| text.parse::<u16>().ok();
        number(hours)
            .and_then(|hours| hours.checked_mul(60)?.checked_add(number(minutes)?))
            .filter(|minutes| (5..=24 * 60).contains(minutes))
            .map(Self)
            .ok_or_else(|| Refusal::BadLength(text.into()))
    }
}

/// How long a break lasts, in minutes: 5 to 30, in steps of 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BreakLength(u32);

impl BreakLength {
    pub(crate) fn new(minutes: u32) -> Result<Self, Refusal> {
        if (5..=30).contains(&minutes) && minutes.is_multiple_of(5) {
            Ok(Self(minutes))
        } else {
            Err(Refusal::BadBreak(minutes))
        }
    }

    fn seconds(self) -> i64 {
        i64::from(self.0) * 60
    }
}

/// What a person can ask of a running block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Wish {
    Break,
    Stop,
}

/// A wish that waits on Hard. The person must ask again once it is ready.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ask {
    wish: Wish,
    ready: Timestamp,
}

pub(crate) enum Answer {
    Now,
    Wait { seconds: i64 },
}

/// How long an ask stays ready, in seconds.
const ASK_LIMIT: i64 = 2 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Block {
    pub(crate) id: BlockId,
    pub(crate) of: Source,
    pub(crate) started: Timestamp,
    /// A moment on the clock, so sleep and a restart change nothing.
    pub(crate) ends: Timestamp,
    /// How many breaks it had.
    breaks: u8,
    ask: Option<Ask>,
    pub(crate) break_ends: Option<Timestamp>,
}

impl Block {
    pub(crate) fn is_from(&self, scheduled: ScheduledId) -> bool {
        self.of == Source::Scheduled(scheduled)
    }

    pub(crate) fn new(id: BlockId, of: Source, started: Timestamp, ends: Timestamp) -> Self {
        Self {
            id,
            of,
            started,
            ends,
            breaks: 0,
            ask: None,
            break_ends: None,
        }
    }

    /// Ends the break and the ask that ran out.
    pub(crate) fn tick(&mut self, now: Timestamp) {
        self.break_ends = self.break_ends.filter(|ends| now < *ends);
        self.ask = self.ask.filter(|ask| now < ask.ready.after(ASK_LIMIT));
    }

    /// On Hard the first ask starts a wait, and the same one after it is
    /// granted.
    pub(crate) fn ask_for(&mut self, wish: Wish, level: Level, now: Timestamp) -> Answer {
        if level == Level::Easy {
            return Answer::Now;
        }
        let asked = self.ask.filter(|ask| ask.wish == wish);
        let ready = asked.map_or_else(|| now.after(self.wait()), |ask| ask.ready);
        if ready <= now {
            return Answer::Now;
        }
        self.ask = Some(Ask { wish, ready });
        Answer::Wait {
            seconds: ready.0 - now.0,
        }
    }

    /// Locked has no breaks and no early stop, so none goes on or waits.
    pub(crate) fn lock(&mut self) {
        self.ask = None;
        self.break_ends = None;
    }

    /// 30 seconds, twice as long after each break, and 8 minutes at most.
    fn wait(&self) -> i64 {
        30 << self.breaks.min(4)
    }

    pub(crate) fn take_break(&mut self, length: BreakLength, now: Timestamp) -> Timestamp {
        let ends = now.after(length.seconds()).min(self.ends);
        self.breaks = self.breaks.saturating_add(1);
        self.ask = None;
        self.break_ends = Some(ends);
        ends
    }
}

/// What a block was made from. It names its list or its scheduled block and
/// never copies them, so a change to either counts at once.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Source {
    Instant { list: ListId, level: Level },
    Scheduled(ScheduledId),
}

/// A running block as the person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Running {
    pub id: BlockId,
    pub name: String,
    pub list: ListId,
    /// The scheduled block that started it.
    pub scheduled: Option<ScheduledId>,
    pub level: Level,
    pub started: When,
    pub seconds_left: i64,
    pub until: When,
    pub break_until: Option<When>,
}
