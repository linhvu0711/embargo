//! The form that shows how to connect an AI app.

use rune::{El, TextStyle, Tx, col, el, row, text};

use crate::command::PROGRAM;
use crate::look::{Look, font};
use crate::parts::{self, Kind};
use crate::window::{self, Window};

const WIDTH: f32 = 580.0;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum AiApp {
    #[default]
    ClaudeCode,
    Codex,
    Other,
}

impl AiApp {
    /// With how wide each name is. Rune starts a growing tab at 0, so a new name
    /// or font needs new widths.
    const TABS: [(Self, f32); 3] = [
        (Self::ClaudeCode, 115.0),
        (Self::Codex, 69.0),
        (Self::Other, 65.0),
    ];

    fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Other => "Other",
        }
    }

    /// What to do, and what to paste for it.
    fn steps(self, list: &str) -> Vec<(String, Option<String>)> {
        let paste = "Open Terminal and paste this line.";
        let attempt = format!("Try it. Ask “Block {list} for 1 hour” or “How long is left?”");
        let with_line = |line: String, session: &str| {
            vec![
                (paste.into(), Some(line)),
                (session.into(), None),
                (attempt.clone(), None),
            ]
        };
        match self {
            Self::ClaudeCode => with_line(
                format!("claude mcp add --scope user embargo -- {PROGRAM} mcp"),
                "Open a new Claude Code session.",
            ),
            Self::Codex => with_line(
                format!("codex mcp add embargo -- {PROGRAM} mcp"),
                "Open a new Codex session.",
            ),
            Self::Other => vec![
                (
                    "Look for “MCP” in the app’s settings. In Claude Desktop, open Settings, then \
                     Developer, then Edit Config."
                        .into(),
                    None,
                ),
                (
                    "Paste this into its list of servers and save it. If the file already lists \
                     other servers, add only the “embargo” part."
                        .into(),
                    Some(format!(
                        r#"{{"mcpServers": {{"embargo": {{
  "command": "{PROGRAM}",
  "args": ["mcp"]
}}}}}}"#
                    )),
                ),
                ("Quit the app and open it again.".into(), None),
                (attempt, None),
            ],
        }
    }
}

pub fn sheet(window: &Window, look: &Look) -> El {
    let about = "You ask in the AI app, and Embargo starts, checks or stops blocks for you. The \
                 same rules hold there.";
    let about = text(about)
        .font(font(13.0, 400.0, 20.0))
        .color(look.text2)
        .wrap();
    let apps = AiApp::TABS.map(|(app, width)| {
        parts::segment(look, app.name(), app == window.ai_app)
            .flex_basis(width)
            .key(app.name())
            .on_press(move |window: &mut Window| window.pick_ai_app(app))
    });
    let steps = window.ai_app.steps(window.example_list());
    let steps = steps.into_iter().enumerate().map(|(n, (words, code))| {
        let step = step(window, look, n + 1, words, code);
        if n == 0 {
            step
        } else {
            let line = parts::row_line(look, 0.0).pin(Some(0.0), Some(0.0), Some(0.0), None);
            // One more for the line.
            step.pt(14.0).child(line)
        }
    });
    let form = col()
        .child(about)
        .child(parts::segmented(look, "AI app").children(apps))
        .child(
            parts::card(look)
                .key(window.ai_app.name())
                .role("list")
                .px(16.0)
                .py(4.0)
                .children(steps),
        );
    let done = parts::button(look, Kind::Main, None, "Done")
        .key("done")
        .on_press(Window::close_sheet)
        .default_button();
    window::frame(
        look,
        "Connect an AI app",
        WIDTH,
        form,
        row()
            .gap(8.0)
            .items_center()
            .child(window::foot_line(window.refused_on_sheet(), look))
            .child(done),
    )
}

fn step(window: &Window, look: &Look, number: usize, words: String, code: Option<String>) -> El {
    let number = text(number.to_string())
        .font(font(12.0, 700.0, 24.0))
        .color(look.ink_text);
    let number = el()
        .size(24.0, 24.0)
        .radius(12.0)
        .center()
        .fill(look.ink)
        .child(number);
    let copy = code.clone().map(|code| {
        parts::copy_button(look, "Copy", window.copied.is_some())
            .key("copy")
            .my(-7.0)
            .on_press(move |window: &mut Window, tx: &mut Tx| window.copy(&code, tx))
    });
    let words = text(words)
        .font(font(13.0, 500.0, 20.0))
        .grow(1.0)
        .min_w(0.0)
        .wrap();
    let code = code.map(|code| {
        let code = text(code)
            .font(TextStyle::new(11.0, 400.0).lh(18.0).mono())
            .selectable(true)
            .wrap_anywhere();
        row()
            .mt(11.0)
            .px(12.0)
            .py(10.0)
            .radius(12.0)
            .fill(look.fill)
            .child(code.grow(1.0).min_w(0.0))
    });
    row()
        .role("listitem")
        .py(13.0)
        .gap(13.0)
        .child(number)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(row().pt(2.0).gap(16.0).child(words).children(copy))
                .children(code),
        )
}
