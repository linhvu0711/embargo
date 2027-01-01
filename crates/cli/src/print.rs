//! The words each answer is printed in.

use embargo_core::{List, Refusal, Reply, Running, Status};

pub fn text(reply: &Reply) -> String {
    match reply {
        Reply::Lists(lists) if lists.is_empty() => {
            "No lists yet. Make one with: embargo list new <NAME> --app <APP> --site <SITE>".into()
        }
        Reply::Lists(lists) => lists.iter().map(list).collect::<Vec<_>>().join("\n"),
        Reply::List(one) => list(one),
        Reply::Deleted(name) => format!("Deleted {name}."),
        Reply::Status(all) => status(all),
        Reply::Started(block) => running(block),
        Reply::Wait { name, seconds } => format!(
            "{name} is on Hard. Wait {}, then run the same command again within 2 minutes.",
            wait(*seconds)
        ),
        Reply::OnBreak { name, until } => format!("{name} is on a break until {until}."),
        Reply::BreakEnded(name) => format!("The break is over. {name} blocks again."),
        Reply::Stopped(name) => format!("Stopped {name}."),
    }
}

fn status(status: &Status) -> String {
    if status.running.is_empty() {
        return Refusal::NothingRuns.to_string();
    }
    status
        .running
        .iter()
        .map(running)
        .collect::<Vec<_>>()
        .join("\n")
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
