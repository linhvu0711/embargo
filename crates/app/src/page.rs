//! The block page: what a browser shows in place of a blocked site. The page
//! itself is `page.html`, and its talk with Embargo is `talk.js`. It draws what
//! `state` says and sends back what the person pressed. Between two answers it
//! counts down by itself.

use embargo_core::{Access, BreakLength, Holding, Press, Target, View};
use serde_json::{Value, json};

use crate::acts::press;
use crate::choices::{About, Choice, Pass, about_time, about_time_alone, choices};
use crate::look::Tone;
use crate::marks::site_mark;
use crate::model::{Act, BlockId, Data, Level, Running};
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

/// Does what the person pressed, `[block, press]`, and gives the new state.
pub fn act(rules: &dyn Rules, site: &str, address: &str, body: &str) -> String {
    let Ok((block, pressed)) = serde_json::from_str::<(u64, Press)>(body) else {
        return state(rules, site, address);
    };
    let refused = press(rules, BlockId(block), pressed).err();
    let refused = refused.map(|words| (block, words));
    of_view(rules.view(), site, address, refused).to_string()
}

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
    let blocks: Vec<_> = blocks.map(|run| block(data, run, solo.many())).collect();
    let access = match solo.access {
        Access::Blocked => "blocked",
        Access::OnBreak => "break",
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

fn block(data: &Data, block: &Running, many: bool) -> Value {
    let span = block.span();
    let choices = choices(data, block, Pass::Elsewhere);
    let under = if many {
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
        "buttons": choices.buttons.iter().filter_map(button).collect::<Vec<_>>(),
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
    }))
}

fn level(level: Level) -> &'static str {
    match level {
        Level::Easy => "easy",
        Level::Hard => "hard",
        Level::Locked => "locked",
    }
}
