//! The Settings page.

use embargo_core::{Appearance, Failed, Request, Update};
use rune::{El, LoopSpec, Span, Tx, col, rich, text};

use crate::acts::Asks;
use crate::command::{Change, Command};
use crate::icons;
use crate::look::{Look, Ramp};
use crate::parts::{self, Kind};
use crate::permits;
use crate::window::{self, Ask, Updates, Window};

pub fn page(window: &Window, look: &Look) -> El {
    let under = |row: El| row.child(parts::row_line(look, parts::BESIDE_TILE));
    let first = parts::card(look)
        .child(appearance(window, look))
        .child(under(come_back(window, look)))
        .child(under(automatic(&window.updates, look)))
        .child(under(version(&window.updates, look)));
    let second = parts::card(look)
        .child(command(window, look))
        .child(under(ai_apps(window, look)));
    let warnings = permits::lines(window, look);
    let body = col()
        .children(warnings.into_iter().map(|line| line.mb(10.0)))
        .child(first)
        .child(parts::heading("Terminal and AI apps"))
        .child(second);
    window::page(window, look, "Settings", None, body)
}

fn appearance(window: &Window, look: &Look) -> El {
    let words = match window.data.appearance {
        Appearance::System => "Follows your Mac.",
        Appearance::Light => "Always light.",
        Appearance::Dark => "Always dark.",
    };
    let choices = [
        (Appearance::System, &icons::DISPLAY, "System"),
        (Appearance::Light, &icons::SUN, "Light"),
        (Appearance::Dark, &icons::MOON, "Dark"),
    ];
    let choices = choices.map(|(choice, picture, name)| {
        parts::icon_segment(look, picture, name, choice == window.data.appearance)
            .key(name)
            .on_press(move |window: &mut Window| {
                window.ask(Request::Appearance(choice));
            })
    });
    let choices = parts::segmented(look, "Appearance").children(choices);
    parts::tile_row(
        look,
        parts::tile(&icons::HALF, Ramp::violet()),
        "Appearance",
        Some(text(words)),
    )
    .child(choices)
}

fn come_back(window: &Window, look: &Look) -> El {
    const NAME: &str = "Come back if force-quit";
    let on = window.data.come_back;
    let tile = parts::tile(&icons::SHIELD, Ramp::green());
    let switch =
        parts::switch(look, NAME, on)
            .key("come-back")
            .on_press(move |window: &mut Window| {
                window.ask(Request::ComeBack(!on));
            });
    let (words, switch) = match window.data.quit_after {
        Some(end) => (
            text(format!(
                "You can turn this off after {}, when the block ends.",
                end.clock()
            )),
            switch.disabled(true).opacity(0.45),
        ),
        None => (
            text("Embargo opens again by itself if someone quits it by force."),
            switch,
        ),
    };
    parts::tile_row(look, tile, NAME, Some(words)).child(switch)
}

fn automatic(updates: &Updates, look: &Look) -> El {
    const NAME: &str = "Install updates automatically";
    let on = updates.automatic;
    let tile = parts::tile(&icons::UPDATE, Ramp::blue());
    parts::tile_row(
        look,
        tile,
        NAME,
        Some(text("Never while a block is running.")),
    )
    .child(
        parts::switch(look, NAME, on)
            .key("automatic")
            .on_press(move |window: &mut Window| window.ask_updates(Ask::Automatic(!on))),
    )
}

fn version(updates: &Updates, look: &Look) -> El {
    let name = format!("Embargo {}", updates.version);
    let line = parts::tile_row(look, parts::logo(36.0), &name, Some(text(about(updates))));
    if matches!(updates.state, Update::Ready { until: Some(_), .. }) {
        return line;
    }
    let again = match updates.state {
        Update::Failed(_) => "Try again",
        _ => "Check now",
    };
    let checks = updates.state == Update::Checking;
    let button = parts::icon_button(look, Kind::Plain, &icons::AGAIN, again)
        .key("check")
        .on_press(|window: &mut Window| window.ask_updates(Ask::Check));
    // The button is round, so only its icon is seen to turn.
    let button = if checks {
        button.looping(LoopSpec::rotation(1.0))
    } else {
        button
    };
    line.child(parts::off_when(checks, button))
}

fn about(updates: &Updates) -> String {
    let failed = match &updates.state {
        Update::Unknown => return "Not checked yet.".into(),
        Update::UpToDate => return "Up to date.".into(),
        Update::Checking => return "Checking for updates…".into(),
        Update::Ready {
            version,
            until: Some(until),
        } => {
            return format!("{version} is ready. It installs after {until}, when the block ends.");
        }
        Update::Ready { version, .. } => return format!("{version} is ready."),
        Update::Failed(Failed::Check) => "Could not check for updates.".into(),
        Update::Failed(Failed::Download(version)) => format!("Could not download {version}."),
        Update::Failed(Failed::Install(version)) => format!("Could not install {version}."),
    };
    if updates.automatic {
        failed + " Embargo tries again tomorrow."
    } else {
        failed
    }
}

fn command(window: &Window, look: &Look) -> El {
    let change = |picture, name, change| {
        let button = parts::icon_button(look, Kind::Plain, picture, name)
            .key("command")
            .on_press(move |window: &mut Window| window.ask_command_change(change));
        parts::off_when(window.command_change.is_some(), button)
    };
    let install = || change(&icons::UPDATE, "Install", Change::Install);
    let remove = || change(&icons::TRASH, "Remove", Change::Remove);
    let copy = |line: &str| {
        let line = line.to_string();
        parts::copy_button(look, "Copy the command", window.copied.is_some())
            .key("copy-command")
            .on_press(move |window: &mut Window, tx: &mut Tx| window.copy(&line, tx))
    };
    let (words, buttons) = match &window.command {
        Command::Missing => (
            text("Start and check blocks from the terminal."),
            vec![install()],
        ),
        Command::Installed => {
            let words = "Installed. Type embargo help in the terminal.";
            let typed = words.find("embargo help").expect("the words name it");
            let bold = Span::new(typed, typed + "embargo help".len()).weight(700.0);
            (rich(words, vec![bold]), vec![remove()])
        }
        Command::Failed(Change::Install, line) => {
            let words = "Not installed: Embargo may not write to /usr/local/bin. Copy the command that \
                         fixes this and run it in Terminal.";
            (text(words), vec![copy(line)])
        }
        Command::Failed(Change::Remove, line) => {
            let words = "Not removed: Embargo may not write to /usr/local/bin. Copy the command that \
                         removes it and run it in Terminal.";
            (text(words), vec![copy(line), remove()])
        }
        Command::NotInApplications => {
            let words = "Not installed: Embargo isn’t in the Applications folder. Move it there and \
                         open it again.";
            (text(words), vec![install()])
        }
    };
    parts::tile_row(
        look,
        parts::tile(&icons::TERMINAL, Ramp::ink()),
        "Command line",
        Some(words),
    )
    .children(buttons)
}

fn ai_apps(window: &Window, look: &Look) -> El {
    let words = format!(
        "Then you can ask Claude Code, for example, to “block {} for 2 hours”.",
        window.example_list()
    );
    let guide = parts::button(look, Kind::Plain, None, "Guide")
        .key("guide")
        .on_press(Window::open_guide);
    parts::tile_row(
        look,
        parts::tile(&icons::SPARK, Ramp::amber()),
        "Connect an AI app",
        Some(text(words)),
    )
    .child(guide)
}

#[cfg(test)]
mod tests {
    use embargo_core::FirstStep;
    use rune::Env;

    use super::*;
    use crate::macos::tests::TestMacOs;
    use crate::view::Rules;
    use crate::view::tests::TestRules;

    #[test]
    fn installs_and_removes_the_command() {
        // Given
        let rules = TestRules::default();
        rules.ask(Request::FirstStep(FirstStep::Done)).unwrap();
        let mac = TestMacOs::default();
        let link = mac.command.clone();
        let env = Env::new(false, 1.0);
        let mut app = window::spec()
            .with_init(|| Window::open(rules, mac))
            .headless_runtime((920.0, 760.0), env);
        app.frame(0.1);
        app.click("Settings");
        app.frame(0.1);
        let line = "the line for Terminal";
        for (press, is_there, failed, then) in [
            ("Install", true, None, "Remove"),
            ("Remove", true, Some(line), "Remove"),
            ("Remove", false, None, "Install"),
            ("Install", true, None, "Remove"),
            ("Remove", true, Some(line), "Remove"),
        ] {
            // When
            app.click_by_role("button", press);
            link.set(is_there);
            app.update(|window, _| window.command_changed(failed.map(String::from)));
            for page in ["Lists", "Settings"] {
                app.frame(0.1);
                app.click(page);
            }
            app.frame(0.1);
            // Then
            assert!(app.find_by_role("button", then).is_ok());
            assert_eq!(
                app.find_by_role("button", "Copy the command").is_ok(),
                failed.is_some()
            );
        }
        // When
        app.click("copy-command");
        // Then
        assert_eq!(app.take_copy_request().as_deref(), Some(line));
        // When
        link.set(false);
        app.frame(1.0);
        // Then
        assert!(app.find_by_role("button", "Install").is_ok());
    }
}
