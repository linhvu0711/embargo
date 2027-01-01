//! The `embargo` command. It asks the running app and prints the answer.

mod app;
mod print;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use embargo_core::Request;

/// Block apps and sites on this Mac.
#[derive(Parser)]
#[command(name = "embargo", flatten_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the running blocks
    Status,
    /// Start a block now
    Start {
        list: String,
        /// 5 minutes to 24 hours, such as 25m, 2h or 1h30m
        length: String,
        /// easy, hard or locked
        level: String,
    },
    /// Open what a block holds for 5 to 30 minutes
    Break {
        minutes: u32,
        /// Its name or number. Needed when more than one block runs
        block: Option<String>,
    },
    /// End a break early
    EndBreak { block: Option<String> },
    /// Stop a block
    Stop { block: Option<String> },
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
    Show { name: Option<String> },
    /// Make a list
    New {
        name: String,
        /// An app's name or bundle ID. Repeat it for more
        #[arg(long = "app", value_name = "APP")]
        apps: Vec<String>,
        /// A site, such as youtube.com. Repeat it for more
        #[arg(long = "site", value_name = "SITE")]
        sites: Vec<String>,
    },
    /// Change a list's name, apps or sites
    Change {
        list: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long = "add-app", value_name = "APP")]
        add_apps: Vec<String>,
        #[arg(long = "add-site", value_name = "SITE")]
        add_sites: Vec<String>,
        #[arg(long = "remove-app", value_name = "APP")]
        remove_apps: Vec<String>,
        #[arg(long = "remove-site", value_name = "SITE")]
        remove_sites: Vec<String>,
    },
    /// Delete a list
    Delete { list: String },
}

#[derive(Subcommand)]
enum ScheduledCommand {
    /// Show one scheduled block, or all of them
    Show { name: Option<String> },
    /// Schedule a block
    New {
        name: String,
        #[arg(long)]
        list: String,
        /// weekdays, weekends, every-day, or days such as mon,wed,fri
        #[arg(long)]
        days: Option<String>,
        /// A time such as 09:30
        #[arg(long, value_name = "TIME")]
        start: String,
        /// On the next day when it is earlier than the start
        #[arg(long, value_name = "TIME")]
        end: String,
        /// easy, hard or locked
        #[arg(long)]
        level: String,
    },
    /// Change a scheduled block
    Change {
        block: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        list: Option<String>,
        #[arg(long)]
        days: Option<String>,
        #[arg(long, value_name = "TIME")]
        start: Option<String>,
        #[arg(long, value_name = "TIME")]
        end: Option<String>,
        #[arg(long)]
        level: Option<String>,
    },
    /// Switch a scheduled block on
    On { block: String },
    /// Switch a scheduled block off
    Off { block: String },
    /// Delete a scheduled block
    Delete { block: String },
}

impl From<Command> for Request {
    fn from(command: Command) -> Self {
        match command {
            Command::Status => Self::Status,
            Command::Start {
                list,
                length,
                level,
            } => Self::Start {
                list,
                length,
                level,
            },
            Command::Break { minutes, block } => Self::Break { minutes, block },
            Command::EndBreak { block } => Self::EndBreak { block },
            Command::Stop { block } => Self::Stop { block },
            Command::List { command } => command.into(),
            Command::Scheduled { command } => command.into(),
        }
    }
}

impl From<ListCommand> for Request {
    fn from(command: ListCommand) -> Self {
        match command {
            ListCommand::Show { name: None } => Self::Lists,
            ListCommand::Show { name: Some(list) } => Self::ShowList { list },
            ListCommand::New { name, apps, sites } => Self::NewList { name, apps, sites },
            ListCommand::Change {
                list,
                name,
                add_apps,
                add_sites,
                remove_apps,
                remove_sites,
            } => Self::ChangeList {
                list,
                name,
                add_apps,
                add_sites,
                remove_apps,
                remove_sites,
            },
            ListCommand::Delete { list } => Self::DeleteList { list },
        }
    }
}

impl From<ScheduledCommand> for Request {
    fn from(command: ScheduledCommand) -> Self {
        match command {
            ScheduledCommand::Show { name: None } => Self::ScheduledBlocks,
            ScheduledCommand::Show { name: Some(block) } => Self::ShowScheduled { block },
            ScheduledCommand::New {
                name,
                list,
                days,
                start,
                end,
                level,
            } => Self::NewScheduled {
                name,
                list,
                days,
                start,
                end,
                level,
            },
            ScheduledCommand::Change {
                block,
                name,
                list,
                days,
                start,
                end,
                level,
            } => Self::ChangeScheduled {
                block,
                name,
                list,
                days,
                start,
                end,
                level,
            },
            ScheduledCommand::On { block } => Self::SwitchScheduled { block, on: true },
            ScheduledCommand::Off { block } => Self::SwitchScheduled { block, on: false },
            ScheduledCommand::Delete { block } => Self::DeleteScheduled { block },
        }
    }
}

fn main() -> ExitCode {
    let request = Cli::parse().command.into();
    let problem = match app::ask(&request) {
        Ok(Ok(reply)) => {
            println!("{}", print::text(&reply));
            return ExitCode::SUCCESS;
        }
        Ok(Err(refusal)) => print::refusal(&refusal),
        Err(problem) => problem,
    };
    eprintln!("{problem}");
    ExitCode::FAILURE
}
