//! What light or dark means for the screens and for macOS.

use embargo_core::Appearance;
use rune::{ColorScheme, Cx};

use crate::look::Look;
use crate::parts;

/// The colors of a screen, which this also gives to all that Rune draws in it.
pub(crate) fn look<S>(choice: Appearance, cx: &mut Cx<S>) -> Look {
    let mut look = Look::new(is_dark(choice, cx.system_dark()));
    if cx.system_reduced_transparency() {
        // With "Reduce transparency" on, Rune leaves out the blur behind a menu.
        look.glass = look.glass.alpha(1.0);
    }
    cx.foreground(look.text);
    cx.web_focus();
    cx.focus_ring(3.0, 2.0, look.focus.alpha(0.6));
    parts::tips(&look, cx);
    look
}

fn is_dark(choice: Appearance, system: bool) -> bool {
    match choice {
        Appearance::System => system,
        Appearance::Light => false,
        Appearance::Dark => true,
    }
}

/// The same choice for the frame that macOS draws.
pub fn scheme(choice: Appearance) -> ColorScheme {
    match choice {
        Appearance::System => ColorScheme::System,
        Appearance::Light => ColorScheme::Light,
        Appearance::Dark => ColorScheme::Dark,
    }
}
