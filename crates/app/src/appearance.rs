//! Light or dark, as the person chose, and the file that keeps it until #6
//! saves everything in one place.

use std::path::PathBuf;
use std::{fs, io};

use rune::ColorScheme;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn is_dark(self, system: bool) -> bool {
        match self {
            Self::System => system,
            Self::Light => false,
            Self::Dark => true,
        }
    }

    /// The same choice for the frame that macOS draws.
    pub fn scheme(self) -> ColorScheme {
        match self {
            Self::System => ColorScheme::System,
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// The file with the choice, in Embargo's own folder.
pub struct Saved {
    folder: PathBuf,
}

impl Saved {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// System when nothing can be read: a wrong choice costs one click.
    pub fn read(&self) -> Appearance {
        match fs::read_to_string(self.folder.join("appearance")).as_deref() {
            Ok("light") => Appearance::Light,
            Ok("dark") => Appearance::Dark,
            _ => Appearance::System,
        }
    }

    /// The new file takes the old one's place when it is whole.
    pub fn write(&self, choice: Appearance) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let new = self.folder.join("appearance.new");
        fs::write(&new, choice.word())?;
        fs::rename(new, self.folder.join("appearance"))
    }
}
