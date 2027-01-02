//! The link that lets a person type a command in Terminal. macOS asks for an
//! administrator's password when the folder isn't the person's to change.

use std::path::Path;
use std::process::{Command, Stdio};

/// Leaves a file of someone else in place. The error is the line that does
/// the same in Terminal. Both paths have no space.
pub fn install(program: &str, link: &str) -> Result<(), String> {
    let folder = Path::new(link).parent().expect("a link is in a folder");
    let folder = format!("mkdir -p {}", folder.display());
    let add = format!("ln -s {program} {link}");
    let is_there = is_ours(program, link);
    let line = format!("{is_there} || {{ {folder} && {add}; }}");
    let why = "Embargo installs the embargo command, so you can use it in Terminal.";
    if run(&line) || run_as_administrator(&line, why) {
        Ok(())
    } else {
        Err(format!("sudo {folder} && sudo {add}"))
    }
}

/// Takes away only a link to this program. The error is the line that does
/// the same in Terminal.
pub fn remove(program: &str, link: &str) -> Result<(), String> {
    let line = removal(program, link);
    let why = "Embargo removes the embargo command from Terminal.";
    if run(&line) || run_as_administrator(&line, why) {
        Ok(())
    } else {
        Err(remove_in_terminal(program, link))
    }
}

/// The line for Terminal that takes away only a link to this program.
pub fn remove_in_terminal(program: &str, link: &str) -> String {
    format!("sudo sh -c '{}'", removal(program, link))
}

fn removal(program: &str, link: &str) -> String {
    format!("! {} || rm {link}", is_ours(program, link))
}

fn is_ours(program: &str, link: &str) -> String {
    format!(r#"[ "$(readlink {link})" = {program} ]"#)
}

fn run(line: &str) -> bool {
    succeeds(Command::new("/bin/sh").args(["-c", line]))
}

fn run_as_administrator(line: &str, why: &str) -> bool {
    let script = "on run {command, why}
        do shell script command with prompt why with administrator privileges
    end run";
    succeeds(Command::new("/usr/bin/osascript").args(["-e", script, line, why]))
}

fn succeeds(command: &mut Command) -> bool {
    let status = command.stdout(Stdio::null()).stderr(Stdio::null()).status();
    status.is_ok_and(|status| status.success())
}
