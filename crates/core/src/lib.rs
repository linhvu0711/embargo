//! The rules: what is blocked, and what to do about it.
//!
//! No `std`, so nothing here can reach macOS or a screen.
#![no_std]

extern crate alloc;

mod list;

pub use list::Blocklist;
