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

use embargo_core::{Damaged, Mac, Now, Refusal, Reply, Request, State, Timestamp, View};

pub use socket::ask;

use file::{Opened, SavedFile};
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
    was_updated: bool,
    /// Dropped last, so that the next engine finds all work done.
    handle: Handle,
}

/// Asks the engine in its own process. While one is left, no other Embargo
/// can use the folder.
#[derive(Clone)]
pub struct Handle {
    keeper: Arc<Keeper>,
    _lock: Arc<File>,
}

impl Handle {
    /// A change is on the disk before this says yes.
    pub fn ask(&self, request: Request) -> Result<Reply, Refusal> {
        let reply = self.keeper.answer(request, Duration::MAX)?;
        Ok(reply.expect("no time is after the longest one"))
    }

    pub fn view(&self) -> View {
        self.keeper.view()
    }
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
    /// `on_now` hears what the blocks do, now and after each change.
    pub fn start(
        folder: &Path,
        mac: impl Mac + Send + Sync + 'static,
        on_now: impl Fn(Now) + Send + Sync + 'static,
    ) -> Result<Engine, StartError> {
        fs::create_dir_all(folder)?;
        // Nobody else on this Mac may reach the socket.
        fs::set_permissions(folder, Permissions::from_mode(0o700))?;
        let lock = File::create(folder.join("embargo.lock"))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => StartError::AlreadyRunning,
            TryLockError::Error(error) => StartError::Io(error),
        })?;
        let keeper = Arc::new(Keeper::open(folder, mac, on_now)?);
        Ok(Engine {
            was_updated: keeper.was_updated,
            _ticker: Ticker::start(keeper.clone())?,
            _server: Server::start(folder, keeper.clone())?,
            handle: Handle {
                keeper,
                _lock: Arc::new(lock),
            },
        })
    }

    pub fn handle(&self) -> Handle {
        self.handle.clone()
    }

    /// Whether another version of Embargo saved what this one opened.
    pub fn was_updated(&self) -> bool {
        self.was_updated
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

struct Kept {
    state: State,
    /// What `on_now` heard last.
    now: Now,
    /// Whether the file holds this state.
    saved: bool,
}

/// Holds the state, and the one way to change it.
struct Keeper {
    kept: Mutex<Kept>,
    damaged: Option<Damaged>,
    was_updated: bool,
    file: SavedFile,
    mac: Box<dyn Mac + Send + Sync>,
    on_now: Box<dyn Fn(Now) + Send + Sync>,
}

impl Keeper {
    fn open(
        folder: &Path,
        mac: impl Mac + Send + Sync + 'static,
        on_now: impl Fn(Now) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let file = SavedFile::new(folder);
        let at = now();
        let Opened {
            mut state,
            damaged,
            was_updated,
        } = file.read(at)?;
        state.tick(at, &mac);
        let now = now_of(&state, at, &mac);
        on_now(now.clone());
        Ok(Self {
            // The first tick saves what the start changed.
            kept: Mutex::new(Kept {
                state,
                now,
                saved: false,
            }),
            damaged,
            was_updated,
            file,
            mac: Box::new(mac),
            on_now: Box::new(on_now),
        })
    }

    fn tick(&self, at: Timestamp) {
        let mut kept = self.kept.lock().unwrap();
        let mut next = kept.state.clone();
        next.tick(at, &*self.mac);
        // Time goes on also when the disk is full. The next tick saves it.
        let saved = (kept.saved && next == kept.state) || self.file.save(&next).is_ok();
        self.keep(&mut kept, next, at, saved);
    }

    /// `None` when the request waited until after that time, since 1970.
    ///
    /// Each request waits for the one before it to be saved, so none is lost.
    fn answer(&self, request: Request, until: Duration) -> Result<Option<Reply>, Refusal> {
        let mut kept = self.kept.lock().unwrap();
        if since_1970() > until {
            return Ok(None);
        }
        let mut next = kept.state.clone();
        let at = now();
        let mut reply = next.answer(request, at, &*self.mac)?;
        if next != kept.state {
            self.file.save(&next).map_err(|_| Refusal::NotSaved)?;
            self.keep(&mut kept, next, at, true);
        }
        if let Reply::Status(status) = &mut reply {
            status.damaged = self.damaged.clone();
        }
        Ok(Some(reply))
    }

    fn view(&self) -> View {
        self.kept.lock().unwrap().state.view(now(), &*self.mac)
    }

    /// Called under the lock, so the last call of `on_now` holds what is
    /// true.
    fn keep(&self, kept: &mut Kept, state: State, at: Timestamp, saved: bool) {
        let now = now_of(&state, at, &*self.mac);
        if now != kept.now {
            (self.on_now)(now.clone());
        }
        *kept = Kept { state, now, saved };
    }
}

fn now_of(state: &State, at: Timestamp, mac: &dyn Mac) -> Now {
    Now {
        held: state.held(),
        until: state.runs_until(at, mac),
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

    use embargo_core::{App, Held};

    use super::*;

    pub(crate) struct NoApps;

    impl Mac for NoApps {
        fn find_app(&self, _: &str) -> Option<App> {
            None
        }

        fn offset_at(&self, _: Timestamp) -> i32 {
            0
        }
    }

    /// An empty folder, gone at the end of the test.
    pub(crate) struct TempFolder(pub(crate) PathBuf);

    impl TempFolder {
        pub(crate) fn new() -> Self {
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

    pub(crate) fn new_list(name: String) -> Request {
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
    fn ends_a_block_also_when_it_cant_save() {
        // Given
        let folder = TempFolder::new();
        let mode = |mode| fs::set_permissions(&folder.0, Permissions::from_mode(mode)).unwrap();
        let keeper = Keeper::open(&folder.0, NoApps, |_| {}).unwrap();
        let start = Request::Start {
            list: "blocked".into(),
            length: "5m".into(),
            level: "easy".into(),
        };
        for request in [new_list("blocked".into()), start] {
            keeper.answer(request, Duration::MAX).unwrap();
        }
        let end = Timestamp(now().0 + 5 * 60);
        let held = || keeper.kept.lock().unwrap().state.held();
        // When
        mode(0o500);
        keeper.tick(end);
        let refused = keeper.answer(new_list("Video".into()), Duration::MAX);
        mode(0o700);
        // Then
        assert_eq!(refused, Err(Refusal::NotSaved));
        assert_eq!(held(), Held::default());
        // When
        keeper.tick(end);
        // Then
        let saved = keeper.file.read(end).unwrap().state;
        assert_eq!(saved, keeper.kept.lock().unwrap().state);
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
