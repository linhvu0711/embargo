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
/// The first good one counts.
const NAMES: [&str; 2] = [NAME, BACKUP];

/// The version of Embargo that runs.
const APP: &str = env!("CARGO_PKG_VERSION");

/// Generic, so that it is written from a borrowed state.
#[derive(Serialize, Deserialize)]
struct Saved<S> {
    /// The form of the file.
    version: u32,
    /// The version of Embargo that wrote it.
    app: String,
    #[serde(flatten)]
    state: S,
}

/// What a start finds.
pub(crate) struct Opened {
    pub state: State,
    pub damaged: Option<Damaged>,
    /// Another version of Embargo wrote the file.
    pub was_updated: bool,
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

    /// An empty state when nothing was saved yet, or when no copy is good. A
    /// file that can't be read gets another name, so no save replaces it.
    pub(crate) fn read(&self, now: Timestamp) -> io::Result<Opened> {
        let good = self.good();
        let mut kept_as = None;
        for name in NAMES {
            if good.as_ref().is_some_and(|(good, _)| *good == name) {
                break;
            }
            kept_as = kept_as.or(self.set_aside(name, now)?);
        }
        let damaged = kept_as.map(|kept_as| Damaged {
            kept_as,
            had_copy: good.is_some(),
        });
        let Some((name, saved)) = good else {
            return Ok(Opened {
                state: State::default(),
                damaged,
                was_updated: false,
            });
        };
        let was_updated = saved.app != APP;
        if was_updated && let Err(error) = self.keep_from(&saved.app, &self.folder.join(name)) {
            // Embargo must still block.
            eprintln!("The file of Embargo {} was not copied: {error}", saved.app);
        }
        Ok(Opened {
            state: saved.state,
            damaged,
            was_updated,
        })
    }

    /// The file, or else its copy, with its name. It only reads.
    fn good(&self) -> Option<(&'static str, Saved<State>)> {
        NAMES.into_iter().find_map(|name| {
            let bytes = fs::read(self.folder.join(name)).ok()?;
            Some((name, decode(&bytes).ok()?))
        })
    }

    /// The new name, when there was a file.
    fn set_aside(&self, name: &str, now: Timestamp) -> io::Result<Option<String>> {
        let kept_as = self.free_name(now);
        match fs::rename(self.folder.join(name), self.folder.join(&kept_as)) {
            Ok(()) => Ok(Some(kept_as)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// A save puts a new file in place, so a second name keeps the old one.
    fn keep_from(&self, version: &str, path: &Path) -> io::Result<()> {
        let copy = self.folder.join(format!("embargo.from-{version}.json"));
        match fs::remove_file(&copy) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => fs::hard_link(path, copy),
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
            app: APP.into(),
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

/// Whether Embargo opens again after a force-quit. It reads the saved file
/// alone, for a program that isn't Embargo.
pub(crate) fn comes_back(folder: &Path) -> bool {
    let good = SavedFile::new(folder).good();
    good.is_none_or(|(_, saved)| saved.state.comes_back())
}

fn decode(bytes: &[u8]) -> io::Result<Saved<State>> {
    let saved: Saved<State> = serde_json::from_slice(bytes)?;
    if saved.version != VERSION || !saved.state.is_sound() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use embargo_core::{Reply, Request};

    use super::*;
    use crate::tests::{NoApps, TempFolder, new_list};

    const NOW: Timestamp = Timestamp(1_800_000_000);

    fn add_list(state: &mut State, name: &str) {
        state.answer(new_list(name.into()), NOW, &NoApps).unwrap();
    }

    fn read(file: &SavedFile) -> (State, Option<Damaged>) {
        let opened = file.read(NOW).unwrap();
        (opened.state, opened.damaged)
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
            let (state, damaged) = read(&file);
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
            let (again, damaged) = read(&file);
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
        assert_eq!(read(&file), (old, None));
        // When
        file.save(&new).unwrap();
        // Then
        assert_eq!(read(&file), (new, None));
    }

    #[test]
    fn copies_the_file_of_another_version_before_it_saves() {
        // Given
        let folder = TempFolder::new();
        let file = SavedFile::new(&folder.0);
        let mut state = State::default();
        add_list(&mut state, "Social");
        file.save(&state).unwrap();
        let path = folder.0.join(NAME);
        let text = fs::read_to_string(&path).unwrap();
        let old = text.replace(&format!(r#""app": "{APP}""#), r#""app": "0.9.0""#);
        fs::write(&path, &old).unwrap();
        // When
        file.read(NOW).unwrap();
        add_list(&mut state, "Video");
        file.save(&state).unwrap();
        // Then
        let copy = fs::read_to_string(folder.0.join("embargo.from-0.9.0.json"));
        assert_eq!(copy.ok(), Some(old));
    }

    #[test]
    fn opens_the_file_of_every_release() {
        let released = Path::new(env!("CARGO_MANIFEST_DIR")).join("released");
        for entry in fs::read_dir(released).unwrap() {
            // Given
            let path = entry.unwrap().path();
            let folder = TempFolder::new();
            fs::copy(&path, folder.0.join(NAME)).unwrap();
            // When
            let (mut state, damaged) = read(&SavedFile::new(&folder.0));
            let mut ask = |request| state.answer(request, NOW, &NoApps).unwrap();
            let lists = ask(Request::Lists);
            let scheduled = ask(Request::ScheduledBlocks);
            // Then
            assert_eq!(damaged, None, "{path:?}");
            let Reply::Lists(lists) = lists else {
                panic!("the answer holds the lists");
            };
            assert!(lists.iter().any(|list| list.name == "Social"), "{path:?}");
            let Reply::ScheduledBlocks(scheduled) = scheduled else {
                panic!("the answer holds the scheduled blocks");
            };
            assert!(
                scheduled.iter().any(|block| block.name == "Work"),
                "{path:?}"
            );
        }
    }
}
