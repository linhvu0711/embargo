//! The words of the notices that macOS shows.

use embargo_core::Notice;

/// The title, and the line under it.
pub fn words(notice: &Notice) -> (String, String) {
    match notice {
        Notice::BlockSoon {
            name,
            list,
            level,
            until,
        } => (
            format!("{name} starts in 5 minutes"),
            format!("{list}, until {}. {level}.", until.time),
        ),
        Notice::BreakEnds { name } => (
            "Your break ends in 1 minute".into(),
            format!("{name} is blocked again after that."),
        ),
    }
}
