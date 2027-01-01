//! The one file that holds all the person's lists and blocks.

use std::fs::{self, File};
use std::io::{self, Write};
use std::iter;
use std::path::{Path, PathBuf};

use embargo_core::{Damaged, State, Timestamp};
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

enum Found {
    Good(State),
    Missing,
    /// It has this name now.
    Damaged(String),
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

    /// An empty state when nothing was saved yet, or when no copy is good.
    pub(crate) fn read(&self, now: Timestamp) -> io::Result<(State, Option<Damaged>)> {
        let kept_as = match self.find(NAME, now)? {
            Found::Good(state) => return Ok((state, None)),
            Found::Missing => None,
            Found::Damaged(kept_as) => Some(kept_as),
        };
        let (state, kept_as, had_copy) = match self.find(BACKUP, now)? {
            Found::Good(state) => (state, kept_as, true),
            Found::Missing => (State::default(), kept_as, false),
            Found::Damaged(copy) => (State::default(), kept_as.or(Some(copy)), false),
        };
        let damaged = kept_as.map(|kept_as| Damaged { kept_as, had_copy });
        Ok((state, damaged))
    }

    /// A file that can't be read gets another name, so no save replaces it.
    fn find(&self, name: &str, now: Timestamp) -> io::Result<Found> {
        let path = self.folder.join(name);
        match fs::read(&path).and_then(|bytes| decode(&bytes)) {
            Ok(state) => Ok(Found::Good(state)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Found::Missing),
            Err(_) => {
                let kept_as = self.free_name(now);
                fs::rename(path, self.folder.join(&kept_as))?;
                Ok(Found::Damaged(kept_as))
            }
        }
    }

    fn free_name(&self, now: Timestamp) -> String {
        let name = format!("embargo.unreadable-{}", now.0);
        iter::once(format!("{name}.json"))
            .chain((2..).map(|n| format!("{name}-{n}.json")))
            .find(|name| !self.folder.join(name).exists())
            .expect("the numbers don't end")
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

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::tests::{NoApps, TempFolder, new_list};

    const NOW: Timestamp = Timestamp(1_800_000_000);

    fn add_list(state: &mut State, name: &str) {
        state.answer(new_list(name.into()), NOW, &NoApps).unwrap();
    }

    #[test]
    fn goes_on_with_the_last_good_copy() {
        for (cut, had_copy) in [(&[NAME][..], true), (&[NAME, BACKUP], false)] {
            // Given
            let folder = TempFolder::new();
            let file = SavedFile::new(&folder.0);
            let mut social = State::default();
            add_list(&mut social, "Social");
            file.save(&social).unwrap();
            let whole = fs::read(folder.0.join(NAME)).unwrap();
            let half = &whole[..whole.len() / 2];
            for name in cut {
                fs::write(folder.0.join(name), half).unwrap();
            }
            // When
            let (state, damaged) = file.read(NOW).unwrap();
            // Then
            let expected = if had_copy { social } else { State::default() };
            assert_eq!(state, expected);
            let kept = [
                "embargo.unreadable-1800000000.json",
                "embargo.unreadable-1800000000-2.json",
            ];
            let first = Damaged {
                kept_as: kept[0].into(),
                had_copy,
            };
            assert_eq!(damaged, Some(first));
            for name in &kept[..cut.len()] {
                assert_eq!(fs::read(folder.0.join(name)).unwrap(), half);
            }
            // What was kept is not read again.
            let (again, damaged) = file.read(NOW).unwrap();
            assert_eq!((again, damaged), (state, None));
        }
    }

    #[test]
    fn changes_nothing_when_a_save_fails() {
        // Given
        let folder = TempFolder::new();
        let mode = |mode| fs::set_permissions(&folder.0, Permissions::from_mode(mode)).unwrap();
        let file = SavedFile::new(&folder.0);
        let mut old = State::default();
        add_list(&mut old, "Social");
        file.save(&old).unwrap();
        let mut new = old.clone();
        add_list(&mut new, "Video");
        // When
        mode(0o500);
        let failed = file.save(&new);
        mode(0o700);
        // Then
        assert!(failed.is_err());
        assert_eq!(file.read(NOW).unwrap(), (old, None));
        // When
        file.save(&new).unwrap();
        // Then
        assert_eq!(file.read(NOW).unwrap(), (new, None));
    }
}
