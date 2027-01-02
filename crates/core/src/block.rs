//! One running block.

use alloc::string::String;
use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::scheduled::ScheduledId;
use crate::{ListId, Mac, Refusal, Timestamp, When};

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
    pub const ALL: [Self; 3] = [Self::Easy, Self::Hard, Self::Locked];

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
    pub fn of_minutes(minutes: u16) -> Option<Self> {
        (5..=24 * 60).contains(&minutes).then_some(Self(minutes))
    }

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
            .and_then(Self::of_minutes)
            .ok_or_else(|| Refusal::BadLength(text.into()))
    }
}

/// How long a break lasts, in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakLength(u32);

impl BreakLength {
    pub const SHORTEST: u32 = 5;
    pub const LONGEST: u32 = 30;
    pub const STEP: u32 = 5;

    pub(crate) fn new(minutes: u32) -> Result<Self, Refusal> {
        if (Self::SHORTEST..=Self::LONGEST).contains(&minutes) && minutes.is_multiple_of(Self::STEP)
        {
            Ok(Self(minutes))
        } else {
            Err(Refusal::BadBreak(minutes))
        }
    }

    pub fn minutes(self) -> u32 {
        self.0
    }

    fn seconds(self) -> i64 {
        i64::from(self.0) * 60
    }
}

/// What a person can ask of a running block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wish {
    Break(BreakLength),
    Stop,
}

impl Wish {
    /// A break of another length is the same wish.
    fn is_like(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Break(_), Self::Break(_)) | (Self::Stop, Self::Stop)
        )
    }
}

/// How far a running block is with what the person asked of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    /// Nothing is asked.
    Running,
    /// The wait on Hard.
    Waiting { wish: Wish, from: When, until: When },
    /// The person can have it now, until the offer is gone.
    Ready { wish: Wish, from: When, until: When },
}

/// A wish that waits on Hard. The person must ask again once it is ready.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ask {
    wish: Wish,
    asked: Timestamp,
    ready: Timestamp,
}

impl Ask {
    fn gone(self) -> Timestamp {
        self.ready.after(ASK_LIMIT)
    }
}

/// From the start of a break to its end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rest {
    pub(crate) from: Timestamp,
    pub(crate) until: Timestamp,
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
    /// The break it is on.
    pub(crate) rest: Option<Rest>,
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
            rest: None,
        }
    }

    /// Ends the break and the ask that ran out.
    pub(crate) fn tick(&mut self, now: Timestamp) {
        self.rest = self.rest.filter(|rest| now < rest.until);
        self.ask = self.ask.filter(|ask| now < ask.gone());
    }

    pub(crate) fn stage(&self, now: Timestamp, mac: &dyn Mac) -> Stage {
        let when = |at| When::new(at, now, mac);
        match self.ask {
            None => Stage::Running,
            Some(ask) if now < ask.ready => Stage::Waiting {
                wish: ask.wish,
                from: when(ask.asked),
                until: when(ask.ready),
            },
            Some(ask) => Stage::Ready {
                wish: ask.wish,
                from: when(ask.ready),
                until: when(ask.gone()),
            },
        }
    }

    /// On Hard the first ask starts a wait, and the same one after it is
    /// granted.
    pub(crate) fn ask_for(
        &mut self,
        wish: Wish,
        level: Level,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Answer {
        if level == Level::Easy {
            return Answer::Now;
        }
        let (asked, ready) = match self.stage(now, mac) {
            Stage::Ready { wish: old, .. } if old.is_like(wish) => return Answer::Now,
            Stage::Waiting {
                wish: old,
                from,
                until,
            } if old.is_like(wish) => (from.at, until.at),
            _ => (now, now.after(self.wait())),
        };
        self.ask = Some(Ask { wish, asked, ready });
        Answer::Wait {
            seconds: ready.0 - now.0,
        }
    }

    pub(crate) fn keep_going(&mut self) {
        self.ask = None;
    }

    /// Locked has no breaks and no early stop, so none goes on or waits.
    pub(crate) fn lock(&mut self) {
        self.ask = None;
        self.rest = None;
    }

    /// 30 seconds, twice as long after each break, and 8 minutes at most.
    pub(crate) fn wait(&self) -> i64 {
        30 << self.breaks.min(4)
    }

    pub(crate) fn take_break(&mut self, length: BreakLength, now: Timestamp) -> Timestamp {
        let until = now.after(length.seconds()).min(self.ends);
        self.breaks = self.breaks.saturating_add(1);
        self.ask = None;
        self.rest = Some(Rest { from: now, until });
        until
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
    pub break_from: Option<When>,
    pub break_until: Option<When>,
    /// How long Hard makes the person wait next, in seconds.
    pub wait: i64,
    pub stage: Stage,
}
