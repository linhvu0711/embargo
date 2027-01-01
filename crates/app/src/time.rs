//! Times, and the words for them. Nothing here reads the clock.

/// A time of day, in minutes since midnight.
#[derive(Clone, Copy, PartialEq)]
pub struct TimeOfDay(pub u16);
