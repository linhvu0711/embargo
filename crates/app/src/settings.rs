//! The Settings page.

use rune::{El, Icon, Span, Tx, col, rich, row, text};

use crate::appearance::Appearance;
use crate::command::{Change, Command};
use crate::icons;
use crate::look::{Look, Ramp, font};
use crate::parts::{self, Kind};
use crate::window::{self, Window};

pub fn page(window: &Window, look: &Look) -> El {
    let first = parts::card(look).child(appearance(window, look));
    let second = parts::card(look)
        .child(command(window, look))
        .child(ai_apps(window, look).child(parts::row_line(look, parts::BESIDE_TILE)));
    let body = col()
        .child(first)
        .child(parts::heading("Terminal and AI apps"))
        .child(second);
    window::page(window, look, "Settings", None, body)
}

fn appearance(window: &Window, look: &Look) -> El {
    let words = match window.appearance {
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
        parts::icon_segment(look, picture, name, choice == window.appearance)
            .key(name)
            .on_press(move |window: &mut Window, tx: &mut Tx| window.set_appearance(choice, tx))
    });
    let choices = parts::segmented(look, "Appearance").children(choices);
    line(
        look,
        &icons::HALF,
        Ramp::violet(),
        "Appearance",
        text(words),
        choices,
    )
}

fn command(window: &Window, look: &Look) -> El {
    let change = |picture, name, change| {
        let button = parts::icon_button(look, Kind::Plain, picture, name)
            .key("command")
            .on_press(move |window: &mut Window| window.ask_command_change(change));
        parts::off_when(window.command_changes, button)
    };
    let install = || change(&icons::UPDATE, "Install", Change::Install);
    let (words, button) = match &window.command {
        Command::Missing => (text("Start and check blocks from the terminal."), install()),
        Command::Installed => {
            let words = "Installed. Type embargo help in the terminal.";
            let typed = words.find("embargo help").expect("the words name it");
            let bold = Span::new(typed, typed + "embargo help".len()).weight(700.0);
            let remove = change(&icons::TRASH, "Remove", Change::Remove);
            (rich(words, vec![bold]), remove)
        }
        Command::Failed(fix) => {
            let words = "Not installed: Embargo may not write to /usr/local/bin. Copy the command that \
                         fixes this and run it in Terminal.";
            let fix = fix.clone();
            let copy = parts::copy_button(look, "Copy the command", window.copied.is_some())
                .key("copy-command")
                .on_press(move |window: &mut Window, tx: &mut Tx| window.copy(&fix, tx));
            (text(words), copy)
        }
        Command::NotInApplications => {
            let words = "Not installed: Embargo isn’t in the Applications folder. Move it there and \
                         open it again.";
            (text(words), install())
        }
    };
    line(
        look,
        &icons::TERMINAL,
        Ramp::ink(),
        "Command line",
        words,
        button,
    )
}

fn ai_apps(window: &Window, look: &Look) -> El {
    let words = format!(
        "Then you can ask Claude Code, for example, to “block {} for 2 hours”.",
        window.example_list()
    );
    let guide = parts::button(look, Kind::Plain, None, "Guide")
        .key("guide")
        .on_press(Window::open_guide);
    line(
        look,
        &icons::SPARK,
        Ramp::amber(),
        "Connect an AI app",
        text(words),
        guide,
    )
}

fn line(look: &Look, picture: &'static Icon, ramp: Ramp, name: &str, words: El, end: El) -> El {
    row()
        .min_h(60.0)
        .px(16.0)
        .py(10.0)
        .gap(13.0)
        .items_center()
        .child(parts::tile(picture, ramp))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(name).font(font(14.0, 600.0, 20.0).tracking(-0.07)))
                .child(words.font(font(12.0, 400.0, 17.0)).color(look.text2).wrap()),
        )
        .child(end)
}
