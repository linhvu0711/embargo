//! The words each answer is printed in.

use embargo_core::{Damaged, List, Refusal, Reply, Running, Scheduled, Status};

/// Who reads the answer. Each one is told how to go on in its own way.
#[derive(Clone, Copy)]
pub enum Reader {
    Terminal,
    AiApp,
}

impl Reader {
    /// What helps the person in Terminal, or the AI app.
    fn pick(self, terminal: &'static str, ai_app: &'static str) -> &'static str {
        match self {
            Self::Terminal => terminal,
            Self::AiApp => ai_app,
        }
    }
}

pub fn text(reply: &Reply, reader: Reader) -> String {
    match reply {
        Reply::Lists(lists) if lists.is_empty() => {
            let how = reader.pick(
                ": embargo list new <NAME> --app <APP> --site <SITE>",
                " the tool list_new.",
            );
            format!("No lists yet. Make one with{how}")
        }
        Reply::Lists(lists) => lines(lists.iter().map(list)),
        Reply::List(one) => list(one),
        Reply::Deleted(name) => format!("Deleted {name}."),
        Reply::Status(all) => status(all, reader),
        Reply::Started(block) => running(block),
        Reply::Wait { name, seconds } => format!(
            "{name} is on Hard. Wait {}, then {} again within 2 minutes.",
            wait(*seconds),
            reader.pick("run the same command", "ask")
        ),
        Reply::OnBreak { name, until } => format!("{name} is on a break until {until}."),
        Reply::BreakEnded(name) => format!("The break is over. {name} blocks again."),
        Reply::Stopped(name) => format!("Stopped {name}."),
        Reply::ScheduledBlocks(blocks) if blocks.is_empty() => {
            let how = reader.pick(
                ": embargo scheduled new <NAME> --list <LIST> --days <DAYS> --start <TIME> \
                 --end <TIME> --level <LEVEL>",
                " the tool scheduled_new.",
            );
            format!("No scheduled blocks yet. Make one with{how}")
        }
        Reply::ScheduledBlocks(blocks) => lines(blocks.iter().map(scheduled)),
        Reply::ScheduledBlock(block) => scheduled(block),
    }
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
    format!("{refusal} {see} with{how}")
}

fn status(status: &Status, reader: Reader) -> String {
    let empty = status
        .running
        .is_empty()
        .then(|| refusal(&Refusal::NothingRuns, reader));
    let next = status.next.as_ref().map(|next| {
        let at = if next.starts.days_ahead == 0 {
            "at "
        } else {
            ""
        };
        format!("Next: {} starts {at}{}.", next.name, next.starts)
    });
    lines(
        (status.damaged.as_ref().map(damaged).into_iter())
            .chain(empty)
            .chain(status.running.iter().map(running))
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
        "Embargo couldn't read its saved file, so it {went_on}. The old file is {}.",
        damaged.kept_as
    )
}

fn lines(lines: impl Iterator<Item = String>) -> String {
    lines.collect::<Vec<_>>().join("\n")
}

fn scheduled(block: &Scheduled) -> String {
    format!(
        "{}: {} {} from {} to {}, {}{}.",
        block.name,
        block.list,
        block.days,
        block.hours.start,
        block.hours.end,
        block.level,
        if block.on { "" } else { ", off" }
    )
}

fn running(block: &Running) -> String {
    let on_break = match &block.break_until {
        Some(until) => format!(", on a break until {until}"),
        None => String::new(),
    };
    format!(
        "{}  {}, {}: {} left, until {}{on_break}.",
        block.id,
        block.name,
        block.level,
        left(block.seconds_left),
        block.until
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

fn list(list: &List) -> String {
    let apps = list.apps.iter().map(|app| app.name.as_str());
    let sites = list.sites.iter().map(|site| site.as_str());
    let items: Vec<&str> = apps.chain(sites).collect();
    format!("{}: {}", list.name, items.join(", "))
}
