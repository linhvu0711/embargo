//! The `embargo` command. It asks the running app and prints the answer, or
//! answers an AI app with `embargo mcp`.

mod app;
mod arguments;
mod layout;
mod mcp;
mod print;

use std::io;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use embargo_core::Request;
use terminal_size::{Width, terminal_size_of};

use arguments::{
    Break, EndBreak, ListChange, ListDelete, ListNew, ListShow, ScheduledChange, ScheduledDelete,
    ScheduledNew, ScheduledOff, ScheduledOn, ScheduledShow, Start, Stop,
};
use print::Reader;

/// Block apps and sites on this Mac.
#[derive(Parser)]
#[command(name = "embargo", flatten_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(flatten)]
    Ask(Ask),
    /// Answer an AI app, which starts this by itself
    Mcp,
}

#[derive(Subcommand)]
enum Ask {
    /// Show the running blocks
    Status,
    /// Start a block now
    Start(Start),
    /// Open what a block holds for 5 to 30 minutes
    Break(Break),
    /// End a break early
    EndBreak(EndBreak),
    /// Stop a block
    Stop(Stop),
    /// The lists of apps and sites that blocks use
    #[command(flatten_help = true)]
    List {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// The blocks that start and end by themselves
    #[command(flatten_help = true)]
    Scheduled {
        #[command(subcommand)]
        command: ScheduledCommand,
    },
}

#[derive(Subcommand)]
enum ListCommand {
    /// Show one list, or all of them
    Show(ListShow),
    /// Make a list
    New(ListNew),
    /// Change a list's name, apps or sites
    Change(ListChange),
    /// Delete a list
    Delete(ListDelete),
}

#[derive(Subcommand)]
enum ScheduledCommand {
    /// Show one scheduled block, or all of them
    Show(ScheduledShow),
    /// Schedule a block
    New(ScheduledNew),
    /// Change a scheduled block
    Change(ScheduledChange),
    /// Switch a scheduled block on
    On(ScheduledOn),
    /// Switch a scheduled block off
    Off(ScheduledOff),
    /// Delete a scheduled block
    Delete(ScheduledDelete),
}

impl From<Ask> for Request {
    fn from(ask: Ask) -> Self {
        match ask {
            Ask::Status => Self::Status,
            Ask::Start(start) => start.into(),
            Ask::Break(pause) => pause.into(),
            Ask::EndBreak(end) => end.into(),
            Ask::Stop(stop) => stop.into(),
            Ask::List { command } => match command {
                ListCommand::Show(show) => show.into(),
                ListCommand::New(new) => new.into(),
                ListCommand::Change(change) => change.into(),
                ListCommand::Delete(delete) => delete.into(),
            },
            Ask::Scheduled { command } => match command {
                ScheduledCommand::Show(show) => show.into(),
                ScheduledCommand::New(new) => new.into(),
                ScheduledCommand::Change(change) => change.into(),
                ScheduledCommand::On(on) => on.into(),
                ScheduledCommand::Off(off) => off.into(),
                ScheduledCommand::Delete(delete) => delete.into(),
            },
        }
    }
}

/// Only the answer's own stream counts, since it can go to a file while errors
/// go to the window.
fn terminal() -> Reader {
    let columns = terminal_size_of(io::stdout()).map(|(Width(columns), _)| columns.into());
    Reader::Terminal { columns }
}

fn main() -> ExitCode {
    let answer = match Cli::parse().command {
        Command::Ask(ask) => app::answer(&ask.into(), terminal()),
        Command::Mcp => {
            return match mcp::run() {
                Ok(()) => ExitCode::SUCCESS,
                Err(problem) => {
                    eprintln!("Embargo can't answer the AI app: {problem}");
                    ExitCode::FAILURE
                }
            };
        }
    };
    match answer {
        Ok(words) => {
            anstream::println!("{words}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            anstream::eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
