//! Keeps what Embargo knows while the app runs: one state, in one file, that
//! the `embargo` command reaches over a socket.

mod file;
mod socket;

use std::fs::{self, File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fmt};

use embargo_core::{Held, Mac, Refusal, State, Timestamp};

pub use socket::ask;

use file::SavedFile;
use socket::Server;

/// Where Embargo keeps its file and its socket. `None` when the person has
/// no home folder.
pub fn folder() -> Option<PathBuf> {
    Some(env::home_dir()?.join("Library/Application Support/Embargo"))
}

const TICK: Duration = Duration::from_secs(1);

/// Runs until it is dropped.
pub struct Engine {
    _server: Server,
    _ticker: Ticker,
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
    /// `on_held` hears what is blocked, now and after each change.
    pub fn start(
        folder: &Path,
        mac: impl Mac + Send + Sync + 'static,
        on_held: impl Fn(Held) + Send + Sync + 'static,
    ) -> Result<Engine, StartError> {
        fs::create_dir_all(folder)?;
        // Nobody else on this Mac may reach the socket.
        fs::set_permissions(folder, Permissions::from_mode(0o700))?;
        let lock = File::create(folder.join("embargo.lock"))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => StartError::AlreadyRunning,
            TryLockError::Error(error) => StartError::Io(error),
        })?;
        let keeper = Arc::new(Keeper::open(folder, mac, on_held)?);
        Ok(Engine {
            _ticker: Ticker::start(keeper.clone())?,
            _server: Server::start(folder, keeper)?,
            _lock: lock,
        })
    }
}

/// Ticks each second until it is dropped.
struct Ticker {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Ticker {
    fn start(keeper: Arc<Keeper>) -> io::Result<Self> {
        let (stop, stopped) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("engine".into())
            .spawn(move || {
                while stopped.recv_timeout(TICK) == Err(RecvTimeoutError::Timeout) {
                    keeper.tick(now());
                }
            })?;
        Ok(Self {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Holds the state, and the one way to change it.
struct Keeper {
    state: Mutex<State>,
    file: SavedFile,
    mac: Box<dyn Mac + Send + Sync>,
    on_held: Box<dyn Fn(Held) + Send + Sync>,
}

impl Keeper {
    fn open(
        folder: &Path,
        mac: impl Mac + Send + Sync + 'static,
        on_held: impl Fn(Held) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let file = SavedFile::new(folder);
        let mut state = file.read()?;
        state.tick(now(), &mac);
        on_held(state.held());
        Ok(Self {
            state: Mutex::new(state),
            file,
            mac: Box::new(mac),
            on_held: Box::new(on_held),
        })
    }

    fn tick(&self, at: Timestamp) {
        // A change that isn't saved is made again at the next tick.
        let _ = self.change(|state, mac| {
            state.tick(at, mac);
            Ok(())
        });
    }

    /// Requests and ticks both change the state here. Each waits for the one
    /// before it to be saved, so none is lost.
    fn change<T>(
        &self,
        edit: impl FnOnce(&mut State, &dyn Mac) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let mut state = self.state.lock().unwrap();
        let mut next = state.clone();
        let result = edit(&mut next, &*self.mac)?;
        if next != *state {
            self.file.save(&next).map_err(|_| Refusal::NotSaved)?;
            let held = next.held();
            let changed = held != state.held();
            *state = next;
            // Still under the lock, so the last call holds what is true.
            if changed {
                (self.on_held)(held);
            }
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

    use embargo_core::{App, Reply, Request};

    use super::*;

    struct NoApps;

    impl Mac for NoApps {
        fn find_app(&self, _: &str) -> Option<App> {
            None
        }

        fn offset_at(&self, _: Timestamp) -> i32 {
            0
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
        Engine::start(&folder.0, NoApps, |_| {})
    }

    fn ask(folder: &TempFolder, request: &Request) -> Reply {
        super::ask(&folder.0, request, Duration::from_secs(10))
            .unwrap()
            .unwrap()
    }

    fn new_list(name: String) -> Request {
        Request::NewList {
            name,
            apps: vec![],
            sites: vec!["youtube.com".into()],
        }
    }

    #[test]
    fn keeps_every_list_made_at_once_also_after_a_restart() {
        // Given
        const THREADS: usize = 8;
        let folder = TempFolder::new();
        let keeper = Arc::new(Keeper::open(&folder.0, NoApps, |_| {}).unwrap());
        let server = Server::start(&folder.0, keeper.clone()).unwrap();
        ask(&folder, &new_list("blocked".into()));
        for minutes in 5..=12 {
            let request = Request::Start {
                list: "blocked".into(),
                length: format!("{minutes}m"),
                level: "easy".into(),
            };
            ask(&folder, &request);
        }
        let started = now();
        let barrier = Barrier::new(THREADS + 1);
        // When
        thread::scope(|scope| {
            // Each block ends at another tick, among the new lists.
            scope.spawn(|| {
                barrier.wait();
                for n in 0..200 {
                    keeper.tick(Timestamp(started.0 + n * 15 * 60 / 199));
                    thread::yield_now();
                }
            });
            for thread in 0..THREADS {
                let (folder, barrier) = (&folder, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    for n in 0..4 {
                        ask(folder, &new_list(format!("{thread} {n}")));
                    }
                });
            }
        });
        drop((server, keeper));
        let _engine = start(&folder).unwrap();
        // Then
        let Reply::Lists(lists) = ask(&folder, &Request::Lists) else {
            panic!("the answer holds the lists");
        };
        let mut names: Vec<String> = lists.into_iter().map(|list| list.name).collect();
        names.sort();
        let mut all: Vec<String> = (0..THREADS)
            .flat_map(|thread| (0..4).map(move |n| format!("{thread} {n}")))
            .collect();
        all.push("blocked".into());
        assert_eq!(names, all);
        let Reply::Status(status) = ask(&folder, &Request::Status) else {
            panic!("the answer holds the status");
        };
        assert_eq!(status.running, []);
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
