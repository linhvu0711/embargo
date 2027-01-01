//! Both ends of the socket: one line of JSON in, one line of JSON out.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use embargo_core::{Refusal, Reply, Request};
use serde::{Deserialize, Serialize};

use crate::{Keeper, now, since_1970};

const NAME: &str = "embargo.sock";
const SIZE: u64 = 64 * 1024;
const REQUEST_TIME: Duration = Duration::from_secs(2);

/// What a change gets to be saved and answered before its caller gives up.
const SAVE_TIME: Duration = Duration::from_secs(1);

#[derive(Serialize, Deserialize)]
struct Message<R> {
    /// Since 1970. A request that waited for longer is dropped, since its
    /// caller has said that it failed.
    until: Duration,
    request: R,
}

/// Sends one request to the running Embargo and waits for the answer.
///
/// The error is `NotFound` or `ConnectionRefused` only when nobody heard the
/// request. After any other error it must not be sent again.
pub fn ask(
    folder: &Path,
    request: &Request,
    limit: Duration,
) -> io::Result<Result<Reply, Refusal>> {
    let message = Message {
        until: since_1970() + limit.saturating_sub(SAVE_TIME),
        request,
    };
    let stream = UnixStream::connect(folder.join(NAME))?;
    limit_waits(&stream, limit)?;
    write_line(&stream, &message)?;
    read_line(&stream)
}

/// Answers each caller until it is dropped.
pub(crate) struct Server {
    path: PathBuf,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Only for the holder of the folder's lock: a socket that is there
    /// already is one that a crash left.
    pub(crate) fn start(folder: &Path, keeper: Arc<Keeper>) -> io::Result<Server> {
        let path = folder.join(NAME);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let thread = thread::Builder::new()
            .name("socket".into())
            .spawn(move || {
                // The scope ends once every caller has its answer.
                thread::scope(|scope| {
                    for stream in listener.incoming().flatten() {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let keeper = &keeper;
                        // A caller that gets no answer says so.
                        let _ = thread::Builder::new()
                            .name("socket answer".into())
                            .spawn_scoped(scope, move || answer(keeper, &stream));
                    }
                });
            })?;
        Ok(Server {
            path,
            stopped,
            thread: Some(thread),
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        // The thread waits for a caller, so this is one.
        if UnixStream::connect(&self.path).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

fn answer(keeper: &Keeper, stream: &UnixStream) -> io::Result<()> {
    limit_waits(stream, REQUEST_TIME)?;
    let message: Message<Request> = read_line(stream.take(SIZE))?;
    let answer = keeper.change(|state, mac| {
        if since_1970() > message.until {
            return Ok(None);
        }
        state.answer(message.request, now(), mac).map(Some)
    });
    match answer.transpose() {
        Some(answer) => write_line(stream, &answer),
        None => Ok(()),
    }
}

fn write_line(mut stream: &UnixStream, value: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    stream.write_all(&line)
}

fn read_line<T: for<'a> Deserialize<'a>>(stream: impl Read) -> io::Result<T> {
    let mut line = Vec::new();
    BufReader::new(stream).read_until(b'\n', &mut line)?;
    Ok(serde_json::from_slice(&line)?)
}

/// Called before anything is sent: on macOS it fails once the other end has
/// closed the socket.
fn limit_waits(stream: &UnixStream, limit: Duration) -> io::Result<()> {
    stream.set_read_timeout(Some(limit))?;
    stream.set_write_timeout(Some(limit))
}
