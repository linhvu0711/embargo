//! What the window asks of macOS. The app answers it on a Mac, and the tests
//! with a made-up one.

use crate::command::Change;
use crate::permits;
use crate::window::Ask;

/// Nothing here waits for macOS.
pub trait MacOs {
    /// The link of the command would lead to this app.
    fn is_in_applications(&self) -> bool;
    /// The link of the command is there, and leads to this app.
    fn has_command(&self) -> bool;
    /// Ends with `Window::command_changed`.
    fn change_command(&self, change: Change);
    fn ask_permits(&self, ask: permits::Ask);
    /// The answer comes in `Window::updates`.
    fn ask_updates(&self, ask: Ask);
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// Does nothing by itself.
    #[derive(Default)]
    pub(crate) struct TestMacOs {
        /// The link of the command is there.
        pub command: Rc<Cell<bool>>,
    }

    impl MacOs for TestMacOs {
        fn is_in_applications(&self) -> bool {
            true
        }

        fn has_command(&self) -> bool {
            self.command.get()
        }

        fn change_command(&self, _: Change) {}

        fn ask_permits(&self, _: permits::Ask) {}

        fn ask_updates(&self, _: Ask) {}
    }
}
