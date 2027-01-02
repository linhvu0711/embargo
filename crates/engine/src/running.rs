//! Tells a program outside Embargo whether Embargo runs, and how it ended, so
//! that it can open Embargo again after a force-quit.

use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::file::comes_back;

const NAME: &str = "running";

/// How long Embargo gets to start, and the least time between two openings.
const START_LIMIT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(100);

/// An update may have taken the app off the disk for a moment.
const TRIES: usize = 6;

/// Why Embargo ends the normal way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leaving {
    Quit,
    /// The person logs out or the Mac shuts down.
    LoggedOut,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    /// Also what a force-quit leaves behind.
    Runs,
    Left(Leaving),
    /// Written by the watcher alone.
    Opening,
}

const WORDS: [(Word, &str); 4] = [
    (Word::Runs, "runs"),
    (Word::Left(Leaving::Quit), "quit"),
    (Word::Left(Leaving::LoggedOut), "logged-out"),
    (Word::Opening, "opening"),
];

/// A file that is locked while Embargo runs. It holds a word, and which start
/// of the Mac the word is from.
struct RunningFile(File);

impl RunningFile {
    fn open(folder: &Path) -> io::Result<Self> {
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        options.open(folder.join(NAME)).map(Self)
    }

    fn write(&self, word: Word, boot: &str) -> io::Result<()> {
        let (_, name) = WORDS
            .iter()
            .find(|(one, _)| *one == word)
            .expect("every word has a name");
        let text = format!("{name}\n{boot}");
        self.0.write_all_at(text.as_bytes(), 0)?;
        self.0.set_len(text.len() as u64)
    }

    /// `None` when nothing was written yet.
    fn read(&self) -> io::Result<Option<(Word, String)>> {
        let mut bytes = [0; 128];
        let length = self.0.read_at(&mut bytes, 0)?;
        let text = String::from_utf8_lossy(&bytes[..length]);
        let (name, boot) = text.split_once('\n').unwrap_or_default();
        let word = WORDS.iter().find(|(_, one)| *one == name);
        Ok(word.map(|(word, _)| (*word, boot.into())))
    }
}

/// Embargo runs until this is dropped.
pub(crate) struct Running {
    file: RunningFile,
    boot: String,
}

impl Running {
    pub(crate) fn start(folder: &Path, boot: &str) -> io::Result<Self> {
        let file = RunningFile::open(folder)?;
        // The watcher holds it while it writes one word, and for up to 10
        // seconds after a crash.
        file.0.lock()?;
        Ok(Self {
            file,
            boot: boot.into(),
        })
    }

    pub(crate) fn has_started(&self) -> io::Result<()> {
        self.file.write(Word::Runs, &self.boot)
    }

    pub(crate) fn will_quit(&self, why: Leaving) -> io::Result<()> {
        self.file.write(Word::Left(why), &self.boot)
    }
}

/// Opens Embargo when the person logs in, and after each force-quit unless
/// they turned that off. Returns once Embargo may stay closed.
///
/// `boot` names this start of the Mac. `pause` waits for that long.
pub fn keep_open(
    folder: &Path,
    boot: &str,
    pause: impl Fn(Duration),
    mut open: impl FnMut(),
) -> io::Result<()> {
    let file = RunningFile::open(folder)?;
    let mut opens = match file.0.try_lock() {
        Ok(()) => match file.read()? {
            Some((Word::Left(Leaving::Quit), from)) => from != boot,
            Some((Word::Runs, from)) => from != boot || comes_back(folder),
            Some((Word::Left(Leaving::LoggedOut) | Word::Opening, _)) | None => true,
        },
        Err(TryLockError::WouldBlock) => {
            file.0.lock()?;
            was_forced(&file, folder)?
        }
        Err(TryLockError::Error(error)) => return Err(error),
    };
    let mut opened: Option<Instant> = None;
    while opens {
        // Else an Embargo that crashes at once would open all the time.
        if let Some(opened) = opened {
            pause(START_LIMIT.saturating_sub(opened.elapsed()));
        }
        opened = Some(Instant::now());
        open_until_it_runs(&file, boot, &pause, &mut open)?;
        file.0.lock()?;
        opens = was_forced(&file, folder)?;
    }
    Ok(())
}

fn was_forced(file: &RunningFile, folder: &Path) -> io::Result<bool> {
    let word = file.read()?.map(|(word, _)| word);
    Ok(word == Some(Word::Runs) && comes_back(folder))
}

/// Takes the lock that the caller holds, and lets go of it.
fn open_until_it_runs(
    file: &RunningFile,
    boot: &str,
    pause: &impl Fn(Duration),
    open: &mut impl FnMut(),
) -> io::Result<()> {
    file.write(Word::Opening, boot)?;
    file.0.unlock()?;
    for _ in 0..TRIES {
        open();
        for _ in 0..START_LIMIT.as_millis() / LOOK.as_millis() {
            if !matches!(file.read()?, Some((Word::Opening, _))) {
                return Ok(());
            }
            pause(LOOK);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "Embargo didn't open.",
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use embargo_core::Request;

    use super::*;
    use crate::Engine;
    use crate::tests::{NoApps, TempFolder};

    #[derive(Clone, Copy, Debug)]
    enum End {
        Forced,
        ForcedWithTheSwitchOff,
        Quit,
    }

    fn end(engine: Engine, how: End) {
        let handle = engine.handle();
        match how {
            End::Forced => {}
            End::ForcedWithTheSwitchOff => {
                handle.ask(Request::ComeBack(false)).unwrap();
            }
            End::Quit => handle.will_quit(Leaving::Quit),
        }
    }

    #[test]
    fn opens_again_only_after_a_force_quit() {
        for (how, watcher_is_first, boot, comes_back) in [
            (End::Forced, true, "today", true),
            (End::ForcedWithTheSwitchOff, true, "today", false),
            (End::Quit, true, "today", false),
            (End::Forced, false, "today", true),
            (End::ForcedWithTheSwitchOff, false, "today", false),
            (End::Quit, false, "today", false),
            (End::Forced, false, "tomorrow", true),
            (End::ForcedWithTheSwitchOff, false, "tomorrow", true),
            (End::Quit, false, "tomorrow", true),
        ] {
            // Given
            let folder = TempFolder::new();
            let start = |boot| {
                let engine = Engine::start(&folder.0, NoApps, boot, |_| {}).unwrap();
                engine.handle().has_started().unwrap();
                engine
            };
            if !watcher_is_first {
                end(start("today"), how);
            }
            let (opens, opened) = mpsc::channel();
            let open = move || opens.send(start(boot)).unwrap();
            thread::scope(|scope| {
                let watcher = scope.spawn(|| keep_open(&folder.0, boot, |_| {}, open));
                // When
                if watcher_is_first {
                    end(opened.recv().unwrap(), how);
                }
                // The watcher drops its end when it is done. With nobody left
                // to hear it, a watcher that isn't done fails.
                let back = opened.into_iter().take(2);
                let back = back.map(|engine| end(engine, End::Quit)).count();
                // Then
                let row = (how, watcher_is_first, boot);
                let done = watcher.join().is_ok_and(|done| done.is_ok());
                assert_eq!((back, done), (usize::from(comes_back), true), "{row:?}");
            });
        }
    }

    #[test]
    fn gives_up_on_an_embargo_that_fails_to_start() {
        // Given
        let folder = TempFolder::new();
        let mut opened = 0;
        let fail = || {
            opened += 1;
            assert!(opened <= TRIES, "it opens without end");
            drop(Engine::start(&folder.0, NoApps, "today", |_| {}).unwrap());
        };
        // When
        let done = keep_open(&folder.0, "today", |_| {}, fail);
        // Then
        assert_eq!(done.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(opened, TRIES);
    }
}
