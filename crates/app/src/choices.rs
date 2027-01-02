//! What a person can do with a running block, in words. The cards and the block
//! page each draw it in their own way.

use embargo_core::{Level, Press};
use rune::Icon;

use crate::icons;
use crate::model::{Act, Asked, Data, Running, Step};
use crate::time::a_wait;

pub(crate) struct Choices {
    /// None when there is nothing to choose and nothing to add.
    pub about: Option<About>,
    /// Stands under `about`, and is smaller.
    pub small: Option<String>,
    pub buttons: Vec<Choice>,
}

pub(crate) enum About {
    Say(String),
    /// The wait is over, and the person has to choose.
    Ask(&'static str),
    /// The slider, for the length of the next break.
    BreakLength,
}

pub(crate) struct Choice {
    pub key: &'static str,
    /// The one that stands out.
    pub main: bool,
    pub picture: Option<&'static Icon>,
    pub words: String,
    pub act: Act,
    pub off: bool,
    /// Its break is as long as the slider says.
    pub slider: bool,
}

/// Only a screen of the app itself has the emergency pass.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Pass {
    Here,
    Elsewhere,
}

/// The words under the timer, where a title above says when the block ends.
pub(crate) fn about_time_alone(block: &Running) -> Option<String> {
    (!matches!(block.step, Step::Running)).then(|| about_time(block))
}

/// The words under the timer.
pub(crate) fn about_time(block: &Running) -> String {
    match (block.step, block.on_break) {
        (Step::Waiting(Asked::Stop, _), _) => "then you can stop".into(),
        (Step::Waiting(Asked::Break, _), _) => "then your break".into(),
        (Step::Ready(..), _) => "to choose".into(),
        (Step::Running, Some(_)) => "of your break left".into(),
        (Step::Running, None) => format!("until {}", block.end.clock()),
    }
}

pub(crate) fn end_break() -> Choice {
    Choice {
        key: "end",
        main: true,
        picture: Some(&icons::BACK),
        words: "End break".into(),
        act: Act::Press(Press::EndBreak),
        off: false,
        slider: false,
    }
}

pub(crate) fn choices(data: &Data, block: &Running, pass: Pass) -> Choices {
    let main = |key, picture, words: &str, press| Choice {
        key,
        main: true,
        picture,
        words: words.into(),
        act: Act::Press(press),
        off: false,
        slider: false,
    };
    let stop = |act, off| Choice {
        key: "stop",
        main: false,
        picture: Some(&icons::STOP),
        words: "Stop block".into(),
        act,
        off,
        slider: false,
    };
    if block.level == Level::Locked && pass == Pass::Elsewhere {
        return Choices {
            about: None,
            small: None,
            buttons: Vec::new(),
        };
    }
    let keep = match block.on_break {
        Some(_) => "Back to my break",
        None => "Keep going",
    };
    let keep = main("keep", None, keep, Press::KeepGoing);
    let minutes = block.pick;
    let (about, small, buttons) = match (block.step, block.on_break) {
        (Step::Waiting(asked, _), on_break) => {
            let then = match asked {
                Asked::Stop => "Then you can stop this block.".into(),
                Asked::Break => format!("Then you can take your {minutes} minute break."),
            };
            let goes_on =
                on_break.map(|span| format!("Your break goes on until {}.", span.until.clock()));
            (About::Say(then), goes_on, vec![keep])
        }
        (Step::Ready(asked, _), on_break) => {
            let goes_on = match on_break {
                Some(_) => "After that, your break goes on.",
                None => "After that, the block goes on.",
            };
            let (question, yes) = match asked {
                Asked::Stop => (
                    "Still want to stop it?",
                    stop(Act::Press(Press::Stop), false),
                ),
                Asked::Break => (
                    "Still want a break?",
                    Choice {
                        key: "take",
                        main: false,
                        picture: Some(&icons::CUP),
                        words: format!("Take {minutes} minutes"),
                        act: Act::Press(Press::Break(minutes)),
                        off: false,
                        slider: false,
                    },
                ),
            };
            (About::Ask(question), Some(goes_on.into()), vec![keep, yes])
        }
        (Step::Running, Some(span)) => {
            let cost = (block.level == Level::Hard)
                .then(|| format!("Stopping takes {}.", a_wait(block.wait)));
            (
                About::Say(format!("Blocked again at {}", span.until.clock())),
                cost,
                vec![end_break(), stop(Act::Press(Press::Stop), false)],
            )
        }
        (Step::Running, None) if block.level == Level::Locked => {
            let no_breaks = About::Say(format!("No breaks until {}.", block.end.clock()));
            let used = (!data.pass).then(|| {
                let next = data.next_pass.date();
                format!("Emergency pass used. Next one on {next}.")
            });
            (no_breaks, used, vec![stop(Act::AskPass, !data.pass)])
        }
        (Step::Running, None) => {
            let wait =
                (block.level == Level::Hard).then(|| format!("after {}", a_wait(block.wait)));
            let words = format!("Take {minutes} min");
            let take = Choice {
                slider: true,
                ..main("ask", None, &words, Press::Break(minutes))
            };
            (
                About::BreakLength,
                wait,
                vec![take, stop(Act::Press(Press::Stop), false)],
            )
        }
    };
    Choices {
        about: Some(about),
        small,
        buttons,
    }
}
