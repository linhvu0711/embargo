//! Times, and the words for them. Nothing here reads the clock.

use std::fmt;
use std::ops::{Add, Sub};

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

/// A time of day, in minutes since midnight.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub struct TimeOfDay(pub u16);

impl TimeOfDay {
    /// What a person typed, as "9", "930" or "09:30".
    pub fn read(typed: &str) -> Option<Self> {
        let typed = typed.trim();
        let (hours, minutes) = match typed.split_once(':') {
            Some(parts) => parts,
            None if typed.len() > 2 => typed.split_at_checked(typed.len() - 2)?,
            None => (typed, "00"),
        };
        let number = |digits: &str| {
            let only_digits = digits.bytes().all(|digit| digit.is_ascii_digit());
            only_digits.then(|| digits.parse::<u16>().ok()).flatten()
        };
        let fits = hours.len() <= 2 && minutes.len() == 2;
        let (hours, minutes) = (number(hours)?, number(minutes)?);
        (fits && hours < 24 && minutes < 60).then_some(Self(hours * 60 + minutes))
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// A whole second on this Mac's clock, since the start of 1970.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
pub struct Moment(pub i64);

impl Moment {
    /// `day` is in days since the start of 1970.
    pub const fn new(day: i64, time: TimeOfDay) -> Self {
        Self(day * DAY + time.0 as i64 * MINUTE)
    }

    pub fn day(self) -> i64 {
        self.0.div_euclid(DAY)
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
        TimeOfDay((self.0.rem_euclid(DAY) / MINUTE) as u16).to_string()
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
        Self(self.0 + seconds)
    }
}

impl Sub for Moment {
    type Output = i64;

    /// The seconds from `earlier` on.
    fn sub(self, earlier: Self) -> i64 {
        self.0 - earlier.0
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

/// "a 30 s wait" or "an 8 min wait"
pub fn a_wait(seconds: i64) -> String {
    match seconds {
        ..MINUTE => format!("a {seconds} s wait"),
        480 => "an 8 min wait".into(),
        _ => format!("a {} min wait", seconds / MINUTE),
    }
}
