//! Opens Embargo when the person logs in, and again after a force-quit.
//! macOS starts this program and keeps it alive.

use std::thread;

use embargo_mac::{boot_id, open_app};

/// macOS starts it again only after a failure, such as a crash. So an Embargo
/// that never opens is no failure: it would be opened without end.
fn main() {
    let Some(folder) = embargo_engine::folder() else {
        return;
    };
    let open = || {
        open_app();
    };
    if let Err(error) = embargo_engine::keep_open(&folder, &boot_id(), thread::sleep, open) {
        eprintln!("Embargo stays closed: {error}");
    }
}
