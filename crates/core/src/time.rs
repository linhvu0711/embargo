//! Moments, days and times of day. Nothing here reads a clock.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::Mac;

const DAY: i64 = 24 * 60 * 60;

/// Seconds since 1970, in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub i64);

impl Timestamp {
    pub(crate) fn after(self, seconds: i64) -> Self {
        Self(self.0 + seconds)
    }
}

/// Minutes since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TimeOfDay(u16);

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

const DAYS: [Day; 7] = [
    Day::Monday,
    Day::Tuesday,
    Day::Wednesday,
    Day::Thursday,
    Day::Friday,
    Day::Saturday,
    Day::Sunday,
];

/// A calendar day where the person is, as the number of days since 1970.
#[derive(Clone, Copy, PartialEq)]
struct Date(i64);

impl Date {
    fn day(self) -> Day {
        // 1 January 1970 was a Thursday.
        DAYS[(self.0 + 3).rem_euclid(7) as usize]
    }
}

fn local(at: Timestamp, mac: &dyn Mac) -> (Date, TimeOfDay) {
    let seconds = at.0 + i64::from(mac.offset_at(at));
    let time = seconds.rem_euclid(DAY) / 60;
    (Date(seconds.div_euclid(DAY)), TimeOfDay(time as u16))
}

/// A moment in the words a person uses for it: `15:36`,
/// `tomorrow at 07:00` or `Monday at 09:00`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct When {
    pub at: Timestamp,
    pub days_ahead: i64,
    pub day: Day,
    pub time: TimeOfDay,
}

impl When {
    pub(crate) fn new(at: Timestamp, now: Timestamp, mac: &dyn Mac) -> Self {
        let (date, time) = local(at, mac);
        let (today, _) = local(now, mac);
        Self {
            at,
            days_ahead: date.0 - today.0,
            day: date.day(),
            time,
        }
    }
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.days_ahead {
            0 => {}
            1 => f.write_str("tomorrow at ")?,
            2..7 => write!(f, "{:?} at ", self.day)?,
            _ => write!(f, "next {:?} at ", self.day)?,
        }
        self.time.fmt(f)
    }
}
