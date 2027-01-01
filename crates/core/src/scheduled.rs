//! A block that starts and ends by itself.

use alloc::string::String;

use serde::{Deserialize, Serialize};

use crate::{Days, Hours, Level, ListId, Mac, Timestamp};

/// Stays the same when the block gets another name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ScheduledId(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ScheduledBlock {
    pub(crate) id: ScheduledId,
    pub(crate) name: String,
    pub(crate) list: ListId,
    pub(crate) days: Days,
    pub(crate) hours: Hours,
    pub(crate) level: Level,
    pub(crate) on: bool,
}

impl ScheduledBlock {
    /// When it ends, if it has to run now.
    pub(crate) fn ends(&self, now: Timestamp, mac: &dyn Mac) -> Option<Timestamp> {
        self.hours.now(&self.days, now, mac).filter(|_| self.on)
    }

    /// Whether it blocks less in any way than it did.
    pub(crate) fn is_looser_than(&self, old: &Self) -> bool {
        self.level < old.level
            || self.list != old.list
            || !self.days.cover(&old.days)
            || !self.hours.cover(old.hours)
            || (old.on && !self.on)
    }
}

/// A scheduled block as the person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scheduled {
    pub name: String,
    /// The name of its list.
    pub list: String,
    pub days: Days,
    pub hours: Hours,
    pub level: Level,
    pub on: bool,
}
