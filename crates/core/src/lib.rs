//! The rules: what is blocked, and what to do about it.
//!
//! No `std`, so nothing here can reach macOS or a screen.
#![no_std]

extern crate alloc;

mod app;
mod block;
mod browser;
mod first;
mod hold;
mod list;
mod request;
mod scheduled;
mod site;
mod state;
mod time;
mod update;

pub use app::{Found, Hiding, Hold, Round, Screen, Step};
pub use block::{BlockId, BreakLength, Length, Level, Running, Stage, Wish};
pub use browser::{Answer, Watch, Why};
pub use first::{FirstRun, FirstStep, Made};
pub use hold::{ListHold, ScheduledHold, WrongTime};
pub use list::{App, Held, List, ListId, NEVER_BLOCKED};
pub use request::{
    Access, Appearance, Choice, Damaged, Edits, Holding, Next, Notice, Press, Refusal, Reply,
    Request, Status, Target, View,
};
pub use scheduled::{Scheduled, ScheduledId};
pub use site::Site;
pub use state::{PASS_AGAIN, State};
pub use time::{Day, Days, Hours, TimeOfDay, Timestamp, When};
pub use update::{End, Failed, Update, UpdateEvent, UpdateStep, Updating};

/// What the rules ask the Mac they run on.
pub trait Mac {
    /// The app a person means by its name or its bundle ID.
    fn find_app(&self, text: &str) -> Option<App>;

    /// How many seconds the Mac's clock is ahead of UTC at that moment.
    fn offset_at(&self, at: Timestamp) -> i32;
}
