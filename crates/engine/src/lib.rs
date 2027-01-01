//! Keeps what Embargo knows while the app runs: one state, in one file, that
//! the `embargo` command reaches over a socket.

mod file;
mod socket;

use std::fs::{self, File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fmt};

use embargo_core::{Mac, Refusal, State, Timestamp};

pub use socket::ask;

use file::SavedFile;
use socket::Server;

/// Where Embargo keeps its file and its socket. `None` when the person has
/// no home folder.
pub fn folder() -> Option<PathBuf> {
    Some(env::home_dir()?.join("Library/Application Support/Embargo"))
}

/// Runs until it is dropped.
pub struct Engine {
    _server: Server,
    /// Dropped last, so that the next engine finds all work done.
    _lock: File,
}

#[derive(Debug)]
pub enum StartError {
    /// Another Embargo uses the folder.
    AlreadyRunning,
    Io(io::Error),
}

impl From<io::Error> for StartError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => f.write_str("Embargo is already running."),
            Self::Io(error) => write!(f, "Embargo can't use its folder: {error}"),
        }
    }
}

impl std::error::Error for StartError {}

impl Engine {
    pub fn start(
        folder: &Path,
        mac: impl Mac + Send + Sync + 'static,
    ) -> Result<Engine, StartError> {
        fs::create_dir_all(folder)?;
        // Nobody else on this Mac may reach the socket.
        fs::set_permissions(folder, Permissions::from_mode(0o700))?;
        let lock = File::create(folder.join("embargo.lock"))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => StartError::AlreadyRunning,
            TryLockError::Error(error) => StartError::Io(error),
        })?;
        let file = SavedFile::new(folder);
        let keeper = Arc::new(Keeper {
            state: Mutex::new(file.read()?),
            file,
            mac: Box::new(mac),
        });
        Ok(Engine {
            _server: Server::start(folder, keeper)?,
            _lock: lock,
        })
    }
}

/// Holds the state, and the one way to change it.
struct Keeper {
    state: Mutex<State>,
    file: SavedFile,
    mac: Box<dyn Mac + Send + Sync>,
}

impl Keeper {
    /// Each change waits for the one before it to be saved, so none is lost.
    fn change<T>(
        &self,
        edit: impl FnOnce(&mut State, &dyn Mac) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let mut state = self.state.lock().unwrap();
        let mut next = state.clone();
        let result = edit(&mut next, &*self.mac)?;
        if next != *state {
            self.file.save(&next).map_err(|_| Refusal::NotSaved)?;
            *state = next;
        }
        Ok(result)
    }
}

fn since_1970() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn now() -> Timestamp {
    Timestamp(since_1970().as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    use embargo_core::{App, Reply, Request};

    use super::*;

    struct NoApps;

    impl Mac for NoApps {
        fn find_app(&self, _: &str) -> Option<App> {
            None
        }
    }

    /// An empty folder, gone at the end of the test.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> Self {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "embargo-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            );
            let folder = env::temp_dir().join(name);
            fs::create_dir(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn start(folder: &TempFolder) -> Result<Engine, StartError> {
        Engine::start(&folder.0, NoApps)
    }

    fn ask(folder: &TempFolder, request: &Request) -> Reply {
        super::ask(&folder.0, request, Duration::from_secs(10))
            .unwrap()
            .unwrap()
    }

    #[test]
    fn keeps_every_list_made_at_once_also_after_a_restart() {
        // Given
        const THREADS: usize = 8;
        let folder = TempFolder::new();
        let engine = start(&folder).unwrap();
        let barrier = Barrier::new(THREADS);
        // When
        thread::scope(|scope| {
            for thread in 0..THREADS {
                let (folder, barrier) = (&folder, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    for n in 0..4 {
                        let request = Request::NewList {
                            name: format!("{thread} {n}"),
                            apps: vec![],
                            sites: vec!["youtube.com".into()],
                        };
                        ask(folder, &request);
                    }
                });
            }
        });
        drop(engine);
        let _engine = start(&folder).unwrap();
        // Then
        let Reply::Lists(lists) = ask(&folder, &Request::Lists) else {
            panic!("the answer holds the lists");
        };
        let mut names: Vec<String> = lists.into_iter().map(|list| list.name).collect();
        names.sort();
        let all: Vec<String> = (0..THREADS)
            .flat_map(|thread| (0..4).map(move |n| format!("{thread} {n}")))
            .collect();
        assert_eq!(names, all);
    }

    #[test]
    fn lets_one_embargo_use_the_folder() {
        // Given
        let folder = TempFolder::new();
        let _first = start(&folder).unwrap();
        // When
        let second = start(&folder);
        // Then
        assert!(matches!(second, Err(StartError::AlreadyRunning)));
    }
}
