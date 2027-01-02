//! Times, and the words for them. Nothing here reads the clock.

use std::ops::{Add, Sub};

pub use embargo_core::TimeOfDay;
use embargo_core::{Refusal, When};

const MINUTE: i64 = 60;
const DAY: i64 = 24 * 60 * MINUTE;

pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// What a person typed, as "9", "930" or "09:30".
pub fn read_time(typed: &str) -> Result<TimeOfDay, Refusal> {
    let typed = typed.trim();
    let digits = typed.bytes().all(|digit| digit.is_ascii_digit());
    if digits && typed.len() > 2 {
        let (hours, minutes) = typed.split_at(typed.len() - 2);
        return format!("{hours}:{minutes}").parse();
    }
    typed.parse()
}

/// A whole second. The two counts start in 1970, and they drift apart by an
/// hour when the clocks change.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd, Eq, Ord)]
pub struct Moment {
    /// In UTC, for how long something takes.
    at: i64,
    /// On this Mac's clock, for the words.
    clock: i64,
}

impl Moment {
    /// A time in the plan of a day, which is in days since the start of 1970.
    /// What it is in UTC is not known, so only its words count.
    pub const fn new(day: i64, time: TimeOfDay) -> Self {
        let clock = day * DAY + time.minutes() as i64 * MINUTE;
        Self { at: clock, clock }
    }

    pub fn real(when: When, today: i64) -> Self {
        let minute = Self::new(today + when.days_ahead, when.time).clock;
        Self {
            at: when.at.0,
            clock: minute + when.at.0.rem_euclid(MINUTE),
        }
    }

    pub fn day(self) -> i64 {
        self.clock.div_euclid(DAY)
    }

    /// Since the start of 1970 in UTC.
    pub fn seconds(self) -> i64 {
        self.at
    }

    /// In whole minutes, as the words say it.
    pub fn minute(self) -> i64 {
        self.clock.div_euclid(MINUTE)
    }

    /// How much of this day is over then, from 0 to 1. Less or more on
    /// another day.
    pub fn part_of(self, day: i64) -> f32 {
        (self.clock - day * DAY) as f32 / DAY as f32
    }

    /// "today", "tomorrow" or "Friday"
    pub fn day_word(self, now: Self) -> &'static str {
        match self.day() - now.day() {
            0 => "today",
            1 => "tomorrow",
            _ => self.weekday(),
        }
    }

    pub fn weekday(self) -> &'static str {
        WEEKDAYS[weekday(self.day())]
    }

    /// "14:36"
    pub fn clock(self) -> String {
        TimeOfDay::at_minute((self.clock.rem_euclid(DAY) / MINUTE) as u16).to_string()
    }

    /// "6 January"
    pub fn date(self) -> String {
        // Years that start in March, so a leap day is the last day of one.
        let day = (self.day() + 719_468).rem_euclid(146_097);
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let name = MONTHS[((month + 2) % 12) as usize];
        format!("{} {name}", day - (153 * month + 2) / 5 + 1)
    }
}

impl Add<i64> for Moment {
    type Output = Self;

    fn add(self, seconds: i64) -> Self {
        Self {
            at: self.at + seconds,
            clock: self.clock + seconds,
        }
    }
}

impl Sub for Moment {
    type Output = i64;

    /// The seconds from `earlier` on.
    fn sub(self, earlier: Self) -> i64 {
        self.at - earlier.at
    }
}

/// Of a day counted from the start of 1970, a Thursday. Monday is 0.
pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// "Every day", "Weekdays" or "Mon, Wed, Fri". Nothing for no day.
pub fn days_word(days: [bool; 7]) -> String {
    match days {
        [true, true, true, true, true, true, true] => "Every day".into(),
        [true, true, true, true, true, false, false] => "Weekdays".into(),
        [false, false, false, false, false, true, true] => "Weekends".into(),
        _ => {
            let names = WEEKDAYS.iter().zip(days);
            let names: Vec<_> = names
                .filter(|(_, on)| *on)
                .map(|(day, _)| &day[..3])
                .collect();
            names.join(", ")
        }
    }
}

/// "25 min" or "2 h"
pub fn length(minutes: u16) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h", minutes / 60)
    }
}

/// A timer: "2:23:48" or "4:57".
pub fn left(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A timer with little room: "2h 24m", "54m" or "40s".
pub fn short(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < MINUTE {
        return format!("{seconds}s");
    }
    let minutes = (seconds + MINUTE - 1) / MINUTE;
    if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

/// "a 30 s wait" or "an 8 min wait"
pub fn a_wait(seconds: i64) -> String {
    match seconds {
        ..MINUTE => format!("a {seconds} s wait"),
        480 => "an 8 min wait".into(),
        _ => format!("a {} min wait", seconds / MINUTE),
    }
}
