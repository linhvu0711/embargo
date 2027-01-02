//! What a block that runs on Hard or Locked still lets a person change.

use alloc::vec::Vec;

use crate::scheduled::ScheduledBlock;
use crate::{BlockId, Days, Held, Hours, Level, ListId, When};

/// On a list, while it lasts: items can come in, and none can go out. The
/// list can't be deleted.
#[derive(Clone, Debug, PartialEq)]
pub struct ListHold {
    /// The running blocks with this list.
    pub by: Vec<BlockId>,
    /// When the last of them ends.
    pub until: When,
    /// The apps and sites that stay on the list.
    pub keeps: Held,
}

/// On a scheduled block that runs, while it lasts: it can only get stricter.
/// It can't be deleted or switched off.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledHold {
    pub until: When,
    /// It can have no other list.
    pub list: ListId,
    /// The days that stay.
    pub days: Days,
    /// The new hours must cover these.
    pub hours: Hours,
    /// A stricter level is fine too.
    pub least: Level,
}

/// The time that a person has to change first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongTime {
    Start,
    End,
}

impl ScheduledHold {
    pub fn check_hours(&self, hours: Hours) -> Result<(), WrongTime> {
        if hours.cover(self.hours) {
            return Ok(());
        }
        // A start that is wrong with the old end too is wrong by itself.
        let old_end = Hours::new(hours.start, self.hours.end);
        match old_end {
            Ok(with_old_end) if with_old_end.cover(self.hours) => Err(WrongTime::End),
            _ => Err(WrongTime::Start),
        }
    }

    /// Whether the block may become this.
    pub(crate) fn allows(&self, new: &ScheduledBlock) -> bool {
        new.on
            && new.level >= self.least
            && new.list == self.list
            && new.days.cover(&self.days)
            && self.check_hours(new.hours).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Day, Timestamp};

    #[test]
    fn says_which_time_would_let_a_person_out() {
        // Given
        let time = |text: &str| text.parse().unwrap();
        let hours = |start, end| Hours::new(time(start), time(end)).unwrap();
        let hold = |hours| ScheduledHold {
            until: When {
                at: Timestamp(0),
                days_ahead: 0,
                day: Day::Monday,
                time: time("17:00"),
            },
            list: ListId(1),
            days: Days::try_from([true; 7]).unwrap(),
            hours,
            least: Level::Hard,
        };
        let day = hold(hours("13:00", "17:00"));
        let night = hold(hours("22:00", "07:00"));
        let (start, end) = (Err(WrongTime::Start), Err(WrongTime::End));
        let table = [
            (&day, "12:00", "17:00", Ok(())),
            (&day, "13:00", "18:00", Ok(())),
            (&day, "13:30", "17:00", start),
            (&day, "13:00", "16:30", end),
            (&day, "12:00", "16:30", end),
            (&night, "21:00", "07:00", Ok(())),
            (&night, "06:00", "07:00", start),
            (&night, "07:00", "08:00", start),
            (&night, "22:00", "06:00", end),
        ];
        for (hold, from, until, expected) in table {
            // When
            let answer = hold.check_hours(hours(from, until));
            // Then
            assert_eq!(answer, expected, "{from} to {until}");
        }
    }
}
