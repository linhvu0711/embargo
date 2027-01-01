//! The rules: what is blocked, and what to do about it.
//!
//! No `std`, so nothing here can reach macOS or a screen.
#![no_std]

extern crate alloc;

mod app;
mod browser;
mod list;
mod request;
mod site;
mod state;
mod time;

pub use app::{Step, next_step};
pub use browser::{Answer, Watch, Why};
pub use list::{App, Held, List, ListId};
pub use request::{Refusal, Reply, Request};
pub use site::Site;
pub use state::State;
pub use time::Timestamp;

/// What the rules ask the Mac they run on.
pub trait Mac {
    /// The app a person means by its name or its bundle ID.
    fn find_app(&self, text: &str) -> Option<App>;
}
