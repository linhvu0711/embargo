//! Moments, days and times of day. Nothing here reads a clock.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use core::ops::Range;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{Mac, Refusal};

const DAY: i64 = 24 * 60 * 60;

/// Seconds since 1970, in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub i64);

impl Timestamp {
    pub(crate) fn after(self, seconds: i64) -> Self {
        Self(self.0 + seconds)
    }
}

/// Minutes since midnight. Saved as `09:30`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    /// This many minutes after midnight. After a whole day it starts again.
    pub const fn at_minute(minutes: u16) -> Self {
        Self(minutes % (24 * 60))
    }

    pub const fn minutes(self) -> u16 {
        self.0
    }
}

impl FromStr for TimeOfDay {
    type Err = Refusal;

    /// Takes `09:30`, `9:30` or `9`.
    fn from_str(text: &str) -> Result<Self, Refusal> {
        let (hours, minutes) = text.trim().split_once(':').unwrap_or((text.trim(), "00"));
        let number = |text: &str, below: u16| {
            let digits = text.len() <= 2 && text.bytes().all(|byte| byte.is_ascii_digit());
            let number = text.parse::<u16>().ok();
            number.filter(|number| digits && *number < below)
        };
        match (number(hours, 24), number(minutes, 60)) {
            (Some(hours), Some(number)) if minutes.len() == 2 => Ok(Self(hours * 60 + number)),
            _ => Err(Refusal::BadTime(text.into())),
        }
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = Refusal;

    fn try_from(text: String) -> Result<Self, Refusal> {
        text.parse()
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> Self {
        time.to_string()
    }
}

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

/// The days of the week a block starts on. Never none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Day>")]
pub struct Days(Vec<Day>);

impl Days {
    /// Whether it has each day, from Monday on.
    pub fn from_monday(&self) -> [bool; 7] {
        DAYS.map(|day| self.0.contains(&day))
    }

    pub(crate) fn cover(&self, others: &Self) -> bool {
        others.0.iter().all(|day| self.0.contains(day))
    }
}

impl TryFrom<Vec<Day>> for Days {
    type Error = Refusal;

    fn try_from(mut days: Vec<Day>) -> Result<Self, Refusal> {
        days.sort();
        days.dedup();
        if days.is_empty() {
            return Err(Refusal::NoDay);
        }
        Ok(Self(days))
    }
}

/// Whether each day is in it, from Monday on.
impl TryFrom<[bool; 7]> for Days {
    type Error = Refusal;

    fn try_from(days: [bool; 7]) -> Result<Self, Refusal> {
        let days = DAYS.into_iter().zip(days);
        let days: Vec<_> = days.filter(|(_, on)| *on).map(|(day, _)| day).collect();
        days.try_into()
    }
}

impl FromStr for Days {
    type Err = Refusal;

    /// Takes `weekdays`, `weekends`, `every-day`, or days such as `mon,wed`, and
    /// what `Display` gives.
    fn from_str(text: &str) -> Result<Self, Refusal> {
        let small = text.to_ascii_lowercase();
        let days: Vec<Day> = match small.trim() {
            "weekdays" => DAYS[..5].into(),
            "weekends" => DAYS[5..].into(),
            "every-day" | "every day" => DAYS.into(),
            days => days
                .split([',', ' '])
                .filter(|word| !word.is_empty())
                .map(|word| {
                    let is = |day: &Day| {
                        let name = day.to_string().to_ascii_lowercase();
                        name == word || name[..3] == *word
                    };
                    let day = DAYS.into_iter().find(is);
                    day.ok_or_else(|| Refusal::BadDays(text.into()))
                })
                .collect::<Result<_, _>>()?,
        };
        days.try_into()
    }
}

/// As in "every day" and "Mon, Wed".
impl fmt::Display for Days {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 == DAYS {
            return f.write_str("every day");
        }
        if self.0 == DAYS[..5] {
            return f.write_str("weekdays");
        }
        if self.0 == DAYS[5..] {
            return f.write_str("weekends");
        }
        for (n, day) in self.0.iter().enumerate() {
            let comma = if n == 0 { "" } else { ", " };
            write!(f, "{comma}{}", &day.to_string()[..3])?;
        }
        Ok(())
    }
}

/// From a start to an end, on the next day when the end is the earlier one.
/// A day names the day it starts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hours {
    pub start: TimeOfDay,
    pub end: TimeOfDay,
}

impl Hours {
    pub fn new(start: TimeOfDay, end: TimeOfDay) -> Result<Self, Refusal> {
        if start == end {
            return Err(Refusal::SameTime(start));
        }
        Ok(Self { start, end })
    }

    /// When they start and end, if it is within them now.
    pub(crate) fn now(
        self,
        days: &Days,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Option<(Timestamp, Timestamp)> {
        let (today, _) = local(now, mac);
        starts(days, today)
            .map(|date| (moment(date, self.start, mac), self.end_on(date, mac)))
            .find(|(start, end)| (*start..*end).contains(&now))
    }

    /// The parts of this day that are within them, in minutes after its
    /// midnight. The day is in days since 1970.
    pub fn on_day(self, days: &Days, day: i64) -> Vec<Range<u16>> {
        const MINUTES: i64 = DAY / 60;
        let part = |start: Date| {
            let midnight = (start.0 - day) * MINUTES;
            let from = midnight + i64::from(self.start.0);
            let until = midnight + self.nights() * MINUTES + i64::from(self.end.0);
            let (from, until) = (from.max(0), until.min(MINUTES));
            (from < until).then_some(from as u16..until as u16)
        };
        starts(days, Date(day)).filter_map(part).collect()
    }

    /// When they start next.
    pub(crate) fn next(self, days: &Days, now: Timestamp, mac: &dyn Mac) -> Option<Timestamp> {
        let (today, _) = local(now, mac);
        (0..=7)
            .map(|ahead| today.plus(ahead))
            .filter(|date| days.0.contains(&date.day()))
            .map(|date| moment(date, self.start, mac))
            .find(|start| *start > now)
    }

    /// Whether the other hours lie within these.
    pub fn cover(self, other: Self) -> bool {
        let end = |hours: Self| (hours.nights(), hours.end);
        self.start <= other.start && end(self) >= end(other)
    }

    fn end_on(self, start: Date, mac: &dyn Mac) -> Timestamp {
        moment(start.plus(self.nights()), self.end, mac)
    }

    /// How many nights lie between its start and its end.
    fn nights(self) -> i64 {
        i64::from(self.ends_next_day())
    }

    /// Whether they end on the day after the one they start on.
    pub fn ends_next_day(self) -> bool {
        self.end <= self.start
    }
}

/// The dates on which hours can start and still run on that date.
fn starts(days: &Days, date: Date) -> impl Iterator<Item = Date> {
    let dates = [date.plus(-1), date].into_iter();
    dates.filter(|date| days.0.contains(&date.day()))
}

/// A calendar day where the person is, as the number of days since 1970.
#[derive(Clone, Copy, PartialEq)]
struct Date(i64);

impl Date {
    fn day(self) -> Day {
        // 1 January 1970 was a Thursday.
        DAYS[(self.0 + 3).rem_euclid(7) as usize]
    }

    fn plus(self, days: i64) -> Self {
        Self(self.0 + days)
    }
}

/// When the Mac's clock shows that time on that day. Which offset holds then
/// depends on the moment itself, so the second answer is the right one, also
/// on a night when the clocks change.
fn moment(date: Date, time: TimeOfDay, mac: &dyn Mac) -> Timestamp {
    let local = date.0 * DAY + i64::from(time.0) * 60;
    let guess = Timestamp(local - i64::from(mac.offset_at(Timestamp(local))));
    Timestamp(local - i64::from(mac.offset_at(guess)))
}

/// The day at that moment, in days since 1970.
pub(crate) fn day_of(at: Timestamp, mac: &dyn Mac) -> i64 {
    let (Date(day), _) = local(at, mac);
    day
}

fn local(at: Timestamp, mac: &dyn Mac) -> (Date, TimeOfDay) {
    let seconds = at.0 + i64::from(mac.offset_at(at));
    let time = seconds.rem_euclid(DAY) / 60;
    (Date(seconds.div_euclid(DAY)), TimeOfDay(time as u16))
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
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
            2..7 => write!(f, "{} at ", self.day)?,
            _ => write!(f, "next {} at ", self.day)?,
        }
        self.time.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_only_the_parts_of_hours_that_are_within_the_day() {
        // Given
        let every_day = Days::try_from([true; 7]).expect("these are seven days");
        let hours = |start: u16, end: u16| {
            let time = |hour: u16| TimeOfDay::at_minute(hour * 60);
            Hours::new(time(start), time(end)).expect("the times differ")
        };

        // When
        let morning = hours(9, 12).on_day(&every_day, 20_000);
        let night = hours(22, 7).on_day(&every_day, 20_000);

        // Then
        let parts = [morning, night].concat();
        assert_eq!(parts, [540..720, 0..420, 1320..1440]);
    }
}
