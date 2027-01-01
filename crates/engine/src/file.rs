//! The one file that holds all the person's lists and blocks.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use embargo_core::State;
use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;
const NAME: &str = "embargo.json";
const BACKUP: &str = "embargo.backup.json";

/// Generic, so that it is written from a borrowed state.
#[derive(Serialize, Deserialize)]
struct Saved<S> {
    version: u32,
    #[serde(flatten)]
    state: S,
}

pub(crate) struct SavedFile {
    folder: PathBuf,
}

impl SavedFile {
    pub(crate) fn new(folder: &Path) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    /// An empty state when nothing was saved yet.
    pub(crate) fn read(&self) -> io::Result<State> {
        match fs::read(self.folder.join(NAME)) {
            Ok(bytes) => decode(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(State::default()),
            Err(error) => Err(error),
        }
    }

    /// A crash at any moment leaves a whole file, the old one or the new one.
    pub(crate) fn save(&self, state: &State) -> io::Result<()> {
        let saved = Saved {
            version: VERSION,
            state,
        };
        let bytes = serde_json::to_vec_pretty(&saved)?;
        self.replace(NAME, &bytes)?;
        // The change counts from here on. The next save makes up for a copy
        // that fails now.
        let _ = self.replace(BACKUP, &bytes);
        Ok(())
    }

    fn replace(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let new = self.folder.join(format!("{name}.new"));
        let mut file = File::create(&new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(new, self.folder.join(name))?;
        // The new name is in place, so a failure here is no reason to say
        // that nothing was saved.
        let _ = File::open(&self.folder).and_then(|folder| folder.sync_all());
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> io::Result<State> {
    let saved: Saved<State> = serde_json::from_slice(bytes)?;
    if saved.version != VERSION || !saved.state.is_sound() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(saved.state)
}
