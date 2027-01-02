//! Asks the Embargo app, and opens it first when it is closed.

use std::io::IsTerminal;
use std::time::{Duration, Instant};
use std::{io, thread};

use embargo_core::{Refusal, Reply, Request};

use crate::layout;
use crate::print::{self, Reader};

const LIMIT: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(100);

/// Both are words for the reader. The error is a refusal, or why no answer
/// came.
pub fn answer(request: &Request, reader: Reader) -> Result<String, String> {
    let problem = match ask(request, reader) {
        Ok(Ok(reply)) => return Ok(print::text(request, &reply, reader)),
        Ok(Err(refusal)) => print::refusal(&refusal, reader),
        Err(problem) => problem,
    };
    Err(print::failed(&problem))
}

/// The outer error says why no answer came.
fn ask(request: &Request, reader: Reader) -> Result<Result<Reply, Refusal>, String> {
    let end = Instant::now() + LIMIT;
    let folder = embargo_engine::folder().ok_or("Embargo can't find your home folder.")?;
    let mut opening = None;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(not_open());
        }
        match embargo_engine::ask(&folder, request, left) {
            Ok(answer) => return Ok(answer),
            Err(error) if nobody_heard(&error) => {}
            Err(error) if took_too_long(&error) => return Err(not_open()),
            Err(error) => return Err(format!("Embargo gave no answer: {error}")),
        }
        if opening.is_none() {
            opening = Some(Opening::show(reader));
            if !embargo_mac::open_app() {
                return Err(not_open());
            }
        }
        thread::sleep(PAUSE);
    }
}

/// The line in Terminal while Embargo opens. It goes when this is dropped.
struct Opening {
    line: Option<String>,
}

impl Opening {
    fn show(reader: Reader) -> Self {
        let seen = matches!(reader, Reader::Terminal { .. }) && io::stderr().is_terminal();
        let line = seen.then(print::opening);
        if let Some(line) = &line {
            anstream::eprint!("{line}");
        }
        Self { line }
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        if let Some(line) = &self.line {
            // Spaces and no colour code, so NO_COLOR gets none at all.
            eprint!("\r{}\r", " ".repeat(layout::width(line)));
        }
    }
}

fn not_open() -> String {
    "Embargo didn't open.".into()
}

fn nobody_heard(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

fn took_too_long(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}
