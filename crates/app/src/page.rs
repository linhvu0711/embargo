//! The block page: what a browser shows in place of a blocked site. The page
//! itself is `page.html`, and its talk with Embargo is `talk.js`. It draws what
//! `state` says and sends back what the person pressed. Between two answers it
//! counts down by itself.

use embargo_core::{Access, BlockId, BreakLength, Holding, Level, Press, Target, View};
use serde_json::{Value, json};

use crate::acts::press;
use crate::choices::{About, Choice, Pass, about_time, about_time_alone, choices, end_break};
use crate::look::Tone;
use crate::marks::site_mark;
use crate::model::{Act, Data, Looks, Running};
use crate::solo::Solo;
use crate::view::Rules;

/// `SECRET` in it stands for the secret of the page's own address.
pub const HTML: &str = concat!(
    include_str!("page.html"),
    "<script nonce=\"SECRET\">\n",
    include_str!("talk.js"),
    "</script>\n",
);
pub const FONT: &[u8] = include_bytes!("../assets/WixMadeforDisplay.ttf");

/// What the page shows now. `site` is the one on a list that covers the
/// `address` the tab had.
pub fn state(rules: &dyn Rules, site: &str, address: &str) -> String {
    of_view(rules.view(), site, address, None).to_string()
}

/// Does what the person pressed, and gives the new state. `body` is
/// `[block, press, minutes]`: the press that `state` gave the button, and the
/// minutes of the slider, if the button has one. None when `body` isn't that.
pub fn act(rules: &dyn Rules, site: &str, address: &str, body: &str) -> Option<String> {
    let (block, pressed, minutes): (u64, Press, Option<u32>) = serde_json::from_str(body).ok()?;
    let pressed = match (pressed, minutes) {
        (pressed, None) => pressed,
        (Press::Break(_), Some(minutes)) => Press::Break(minutes),
        _ => return None,
    };
    let refused = press(rules, BlockId(block), pressed).err();
    let refused = refused.map(|words| (block, words));
    let mut state = of_view(rules.view(), site, address, refused);
    if matches!(pressed, Press::Break(_)) && state["access"] == ON_BREAK {
        // The page goes to the site.
        state["opens"] = true.into();
    }
    Some(state.to_string())
}

/// As `access` in the state.
const ON_BREAK: &str = "break";

fn of_view(view: View, site: &str, address: &str, refused: Option<(u64, String)>) -> Value {
    let holding = view.holding(&Target::Page(address.into()));
    let mut data = Data::default();
    data.show(view);
    data.refused = refused.map(|(block, words)| (Some(BlockId(block)), words));
    of_holding(&data, &holding, site)
}

/// What the page shows when these blocks have the site.
pub fn of_holding(data: &Data, holding: &Holding, site: &str) -> Value {
    let solo = &Solo::new(data, holding, site);
    let blocks = solo.blocks.iter();
    let blocks: Vec<_> = blocks.map(|run| block(data, run, solo)).collect();
    let access = match solo.access {
        Access::Blocked => "blocked",
        Access::OnBreak => ON_BREAK,
        Access::Over => "over",
    };
    json!({
        "now": data.now.seconds(),
        "site": site,
        "mark": site_mark(site),
        "access": access,
        "many": solo.many(),
        "tone": solo.level().map_or("break", level),
        "title": solo.title,
        "line": solo.line,
        "blocks": blocks,
        "lengths": [
            BreakLength::SHORTEST,
            BreakLength::LONGEST,
            BreakLength::STEP,
        ],
    })
}

fn block(data: &Data, block: &Running, solo: &Solo) -> Value {
    let span = block.span();
    let choices = choices(data, block, Pass::Elsewhere);
    // The site is open, so all that is left to do is to end that.
    let buttons = match solo.access {
        Access::OnBreak => vec![end_break()],
        _ => choices.buttons,
    };
    let under = if solo.many() {
        Some(about_time(block))
    } else {
        about_time_alone(block)
    };
    let about = choices.about.map(|about| match about {
        About::Say(words) => json!({ "say": words }),
        About::Ask(words) => json!({ "ask": words }),
        About::BreakLength => json!({ "pick": block.pick }),
    });
    let refused = match &data.refused {
        Some((Some(id), words)) if *id == block.id => Some(words),
        _ => None,
    };
    let Tone { wall, .. } = block.tone();
    json!({
        "id": block.id.0,
        "name": block.name,
        "level": level(block.level),
        "chip": block.level.name(),
        "tone": block.on_break.map_or(level(block.level), |_| "break"),
        "wall": [wall.0, wall.1],
        "from": span.from.seconds(),
        "until": span.until.seconds(),
        "under": under,
        "about": about,
        "small": choices.small,
        "buttons": buttons.iter().filter_map(button).collect::<Vec<_>>(),
        "refused": refused,
    })
}

/// None for what only the app itself can do.
fn button(choice: &Choice) -> Option<Value> {
    let Act::Press(press) = choice.act else {
        return None;
    };
    Some(json!({
        "key": choice.key,
        "main": choice.main,
        "words": choice.words,
        "press": press,
        "slider": choice.slider,
    }))
}

fn level(level: Level) -> &'static str {
    match level {
        Level::Easy => "easy",
        Level::Hard => "hard",
        Level::Locked => "locked",
    }
}

#[cfg(test)]
mod tests {
    use embargo_core::Request;

    use super::*;
    use crate::view::tests::TestRules;

    const ADDRESS: &str = "https://youtube.com/";

    /// An Easy block on youtube.com runs.
    fn rules() -> TestRules {
        let rules = TestRules::default();
        let list = Request::NewList {
            name: "Social".into(),
            apps: vec![],
            sites: vec!["youtube.com".into()],
        };
        let start = Request::Start {
            list: "Social".into(),
            length: "1h".into(),
            level: "easy".into(),
        };
        for request in [list, start] {
            rules.ask(request).unwrap();
        }
        rules
    }

    fn state_of(rules: &TestRules) -> Value {
        serde_json::from_str(&state(rules, "youtube.com", ADDRESS)).unwrap()
    }

    fn press_of(rules: &TestRules, body: &str) -> Option<Value> {
        let state = act(rules, "youtube.com", ADDRESS, body)?;
        Some(serde_json::from_str(&state).unwrap())
    }

    #[test]
    fn a_press_from_the_page_takes_a_break_and_ends_it() {
        // Given
        let rules = rules();
        let press = |state: &Value, slider: bool, minutes: Option<u32>| {
            let block = &state["blocks"][0];
            let mut buttons = block["buttons"].as_array().unwrap().iter();
            let button = buttons.find(|it| it["slider"] == slider).unwrap();
            let body = json!([block["id"], button["press"], minutes]);
            press_of(&rules, &body.to_string()).unwrap()
        };
        // When
        let on_break = press(&state_of(&rules), true, Some(10));
        let after = press(&on_break, false, None);
        // Then
        let block = &on_break["blocks"][0];
        let seconds = block["until"].as_i64().unwrap() - block["from"].as_i64().unwrap();
        let opens = &on_break["opens"];
        assert_eq!(
            (&on_break["access"], opens, seconds),
            (&json!("break"), &json!(true), 600)
        );
        assert_eq!(
            (&after["access"], &after["opens"]),
            (&json!("blocked"), &json!(null))
        );
    }

    #[test]
    fn gives_no_answer_to_a_press_it_cant_read() {
        // Given
        let rules = rules();
        let before = state_of(&rules);
        let block = &before["blocks"][0]["id"];
        let unknown = json!([block, "Dance", null]).to_string();
        let minutes = json!([block, "Stop", 10]).to_string();
        for body in ["", &unknown, &minutes] {
            // When
            let answer = press_of(&rules, body);
            // Then
            assert_eq!(answer, None, "{body}");
            assert_eq!(state_of(&rules), before, "{body}");
        }
    }
}
