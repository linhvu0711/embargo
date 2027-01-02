//! The words and colours each answer is printed in.

use std::slice;

use anstyle::{AnsiColor, Style};
use embargo_core::{Damaged, Level, List, Refusal, Reply, Request, Running, Scheduled, Status};

use crate::layout::{self, Row, paint};

const GREEN: Style = AnsiColor::Green.on_default();
const YELLOW: Style = AnsiColor::Yellow.on_default();
const RED: Style = AnsiColor::Red.on_default();
const BLUE: Style = AnsiColor::Blue.on_default();
const GREY: Style = AnsiColor::BrightBlack.on_default();
const BOLD: Style = Style::new().bold();

/// How many steps the bar of the time left has.
const STEPS: i64 = 10;

/// Who reads the answer. Each one is told how to go on in its own way.
#[derive(Clone, Copy)]
pub enum Reader {
    Terminal {
        /// The width of the window. `None` when the answer goes to a file or
        /// another program.
        columns: Option<usize>,
    },
    AiApp,
}

impl Reader {
    /// What helps the person in Terminal, or the AI app.
    fn pick(self, terminal: &'static str, ai_app: &'static str) -> &'static str {
        match self {
            Self::Terminal { .. } => terminal,
            Self::AiApp => ai_app,
        }
    }

    fn columns(self) -> Option<usize> {
        match self {
            Self::Terminal { columns } => columns,
            Self::AiApp => None,
        }
    }
}

pub fn text(request: &Request, reply: &Reply, reader: Reader) -> String {
    match reply {
        Reply::Lists(lists) if lists.is_empty() => {
            let how = reader.pick(
                ": embargo list new <NAME> --app <APP> --site <SITE>",
                " the tool list_new.",
            );
            format!("No lists yet.\n{}", hint("Make one", how))
        }
        Reply::Lists(lists) => {
            let groups = lists.iter().map(|one| list(one, reader));
            parts(groups.chain([count(lists.len(), "list")]))
        }
        Reply::List(one) => match did(request) {
            None => list(one, reader),
            Some(did) => format!("{}\n{}", done(did, &one.name), contents(one, reader)),
        },
        Reply::Deleted(name) => done("Deleted", name),
        Reply::Status(all) => status(all, reader),
        Reply::Started(block) => format!(
            "{}  {}  {}, until {}",
            done("Started", &block.name),
            level(block.level),
            left(block.seconds_left),
            block.until
        ),
        Reply::Wait { name, seconds } => {
            let how = reader.pick("run the same command", "ask");
            format!(
                "{} {name} is on Hard. Wait {}.\n{}",
                paint(YELLOW, "○"),
                wait(*seconds),
                paint(GREY, format!("  Then {how} again within 2 minutes."))
            )
        }
        Reply::OnBreak { name, until } => ok(format!("{name} is on a break until {until}.")),
        Reply::BreakEnded(name) => ok(format!("The break is over. {name} blocks again.")),
        Reply::Stopped(name) => done("Stopped", name),
        Reply::ScheduledBlocks(blocks) if blocks.is_empty() => {
            let how = reader.pick(
                ": embargo scheduled new <NAME> --list <LIST> --days <DAYS> --start <TIME> \
                 --end <TIME> --level <LEVEL>",
                " the tool scheduled_new.",
            );
            format!("No scheduled blocks yet.\n{}", hint("Make one", how))
        }
        Reply::ScheduledBlocks(blocks) => format!(
            "{}\n  {}",
            scheduled(blocks, reader),
            count(blocks.len(), "scheduled block")
        ),
        Reply::ScheduledBlock(block) => match did(request) {
            None => scheduled(slice::from_ref(block), reader),
            Some(did) => format!(
                "{}  {}  {}  {}  {}{}",
                done(did, &block.name),
                block.list,
                block.days,
                hours(block),
                level(block.level),
                if block.on { "" } else { "  off" }
            ),
        },
        Reply::Done => "Done.".into(),
    }
}

/// What was done to the list or scheduled block in the answer. `None` when
/// the reader only asked to see it.
fn did(request: &Request) -> Option<&'static str> {
    match request {
        Request::NewList { .. } => Some("Made"),
        Request::NewScheduled { .. } => Some("Scheduled"),
        Request::ChangeList { .. } | Request::ChangeScheduled { .. } => Some("Changed"),
        Request::SwitchScheduled { on: true, .. } => Some("Switched on"),
        Request::SwitchScheduled { on: false, .. } => Some("Switched off"),
        _ => None,
    }
}

fn done(did: &str, name: &str) -> String {
    ok(format!("{did} {}", paint(BOLD, name)))
}

fn ok(words: String) -> String {
    format!("{} {words}", paint(GREEN, "✔"))
}

pub fn opening() -> String {
    paint(GREY, "Opening Embargo…")
}

pub fn failed(problem: &str) -> String {
    format!("{} {problem}", paint(RED, "✘"))
}

pub fn refusal(refusal: &Refusal, reader: Reader) -> String {
    let (see, how) = match refusal {
        Refusal::NoSuchList(_) => (
            "See them",
            reader.pick(": embargo list show", " the tool list_show."),
        ),
        Refusal::NoSuchScheduled(_) => (
            "See them",
            reader.pick(": embargo scheduled show", " the tool scheduled_show."),
        ),
        Refusal::NothingRuns => (
            "Start one",
            reader.pick(
                ": embargo start <LIST> <LENGTH> <LEVEL>",
                " the tool start.",
            ),
        ),
        Refusal::NoSuchBlock(_) => (
            "See them",
            reader.pick(": embargo status", " the tool status."),
        ),
        _ => return refusal.to_string(),
    };
    format!("{refusal}\n{}", hint(see, how))
}

/// What helps, on a line of its own.
fn hint(what: &str, how: &str) -> String {
    paint(GREY, format!("  {what} with{how}"))
}

fn status(status: &Status, reader: Reader) -> String {
    let blocks = if status.running.is_empty() {
        refusal(&Refusal::NothingRuns, reader)
    } else {
        running(&status.running, reader)
    };
    let next = status.next.as_ref().map(|next| {
        let at = if next.starts.days_ahead == 0 {
            "at "
        } else {
            ""
        };
        format!(
            "{}  {}  {at}{}",
            paint(BOLD, "Next"),
            next.name,
            next.starts
        )
    });
    parts(
        (status.damaged.as_ref().map(damaged).into_iter())
            .chain([blocks])
            .chain(next),
    )
}

fn damaged(damaged: &Damaged) -> String {
    let went_on = if damaged.had_copy {
        "went on with the last good copy"
    } else {
        "started empty"
    };
    format!(
        "{} Embargo couldn't read its saved file, so it {went_on}. The old file is {}.",
        paint(YELLOW, "!"),
        damaged.kept_as
    )
}

/// With an empty line between them.
fn parts(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join("\n\n")
}

fn count(number: usize, one: &str) -> String {
    let many = if number == 1 { "" } else { "s" };
    paint(GREY, format!("{number} {one}{many}"))
}

fn headings<const N: usize>(words: [&str; N]) -> Row {
    Row {
        cells: words.map(|word| paint(GREY, word)).into(),
        note: None,
    }
}

fn scheduled(blocks: &[Scheduled], reader: Reader) -> String {
    let mut rows = vec![headings(["block", "list", "days", "hours", "level"])];
    rows.extend(blocks.iter().map(|block| {
        let cells = vec![
            block.name.clone(),
            block.list.clone(),
            block.days.to_string(),
            hours(block),
        ];
        if block.on {
            let cells = cells.into_iter().chain([level(block.level)]).collect();
            return Row { cells, note: None };
        }
        let cells = cells.into_iter().chain([dot(block.level)]);
        Row {
            cells: cells.map(|cell| paint(GREY, cell)).collect(),
            note: Some(paint(GREY, "off")),
        }
    }));
    layout::table(&rows, reader.columns())
}

fn hours(block: &Scheduled) -> String {
    format!("{} to {}", block.hours.start, block.hours.end)
}

fn running(blocks: &[Running], reader: Reader) -> String {
    let mut rows = vec![headings(["#", "block", "level", "left", "until"])];
    rows.extend(blocks.iter().map(|block| {
        let on_break = |until| paint(BLUE, format!("on a break until {until}"));
        Row {
            cells: vec![
                block.id.to_string(),
                block.name.clone(),
                level(block.level),
                format!("{}  {}", bar(block), left(block.seconds_left)),
                block.until.to_string(),
            ],
            note: block.break_until.map(on_break),
        }
    }));
    let table = layout::table(&rows, reader.columns());
    format!("{table}\n  {}", count(blocks.len(), "block"))
}

fn level(level: Level) -> String {
    paint(color(level), dot(level))
}

fn dot(level: Level) -> String {
    format!("● {level}")
}

fn color(level: Level) -> Style {
    match level {
        Level::Easy => GREEN,
        Level::Hard => YELLOW,
        Level::Locked => RED,
    }
}

/// The share of its time that is left, rounded up, so a step stays lit until
/// the block ends.
fn bar(block: &Running) -> String {
    // A clock that was set back can put the start after the end.
    let whole = (block.until.at.0 - block.started.at.0).max(1);
    let lit = (block.seconds_left * STEPS + whole - 1) / whole;
    let lit = lit.clamp(1, STEPS) as usize;
    format!(
        "{}{}",
        paint(color(block.level), "▰".repeat(lit)),
        paint(GREY, "▱".repeat(STEPS as usize - lit))
    )
}

fn wait(seconds: i64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, 0) => format!("{minutes} min"),
        (minutes, seconds) => format!("{minutes} min {seconds} s"),
    }
}

/// Whole minutes, rounded up, and seconds only under a minute.
fn left(seconds: i64) -> String {
    if seconds < 60 {
        return format!("{seconds} s");
    }
    let minutes = (seconds + 59) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

fn list(list: &List, reader: Reader) -> String {
    format!("{}\n{}", paint(BOLD, &list.name), contents(list, reader))
}

fn contents(list: &List, reader: Reader) -> String {
    let apps: Vec<&str> = list.apps.iter().map(|app| app.name.as_str()).collect();
    let sites: Vec<&str> = list.sites.iter().map(|site| site.as_str()).collect();
    [("apps ", apps), ("sites", sites)]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(label, items)| layout::items(&paint(GREY, label), &items, reader.columns()))
        .collect::<Vec<_>>()
        .join("\n")
}
