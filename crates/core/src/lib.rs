//! The rules: what is blocked, and what to do about it.
//!
//! No `std`, so nothing here can reach macOS or a screen.
#![no_std]

extern crate alloc;

mod browser;
mod list;

pub use browser::{Answer, Watch, Why};
pub use list::Blocklist;
