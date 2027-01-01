//! What light or dark means for the screens and for macOS.

use embargo_core::Appearance;
use rune::ColorScheme;

pub(crate) fn is_dark(choice: Appearance, system: bool) -> bool {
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
