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
    /// The lists of apps and sites that blocks use
    #[command(flatten_help = true)]
    List {
        #[command(subcommand)]
        command: ListCommand,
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
}

impl From<Command> for Request {
    fn from(command: Command) -> Self {
        match command {
            Command::List { command } => command.into(),
        }
    }
}

impl From<ListCommand> for Request {
    fn from(command: ListCommand) -> Self {
        match command {
            ListCommand::Show { name: None } => Self::Lists,
            ListCommand::Show { name: Some(list) } => Self::ShowList { list },
            ListCommand::New { name, apps, sites } => Self::NewList { name, apps, sites },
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
        Ok(Err(refusal)) => refusal.to_string(),
        Err(problem) => problem,
    };
    eprintln!("{problem}");
    ExitCode::FAILURE
}
