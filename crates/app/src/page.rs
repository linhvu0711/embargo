//! The block page: what a browser shows in place of a blocked site. The page
//! itself is `page.html`. It draws what `state` says and sends back what the
//! person pressed.

use embargo_core::{Access, BreakLength, Press, Target, View};
use serde_json::{Value, json};

use crate::acts::press;
use crate::choices::{About, Choice, Pass, about_time, choices};
use crate::look::Tone;
use crate::marks::site_mark;
use crate::model::{Act, BlockId, Data, Level, Running};
use crate::ring::lit;
use crate::solo::Solo;
use crate::time::left;
use crate::view::Rules;

/// `SECRET` in it stands for the secret of the page's own address.
pub const HTML: &str = include_str!("page.html");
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
    of_solo(&data, &Solo::new(&data, &holding, site), site)
}

/// What the page shows when each running block has the site.
pub fn of_data(data: &Data, site: &str) -> String {
    let blocks: Vec<_> = data.running.iter().collect();
    let access = if blocks.is_empty() {
        Access::Over
    } else if blocks.iter().all(|block| block.on_break.is_some()) {
        Access::OnBreak
    } else {
        Access::Blocked
    };
    of_solo(data, &Solo::of(blocks, access, site), site).to_string()
}

fn of_solo(data: &Data, solo: &Solo, site: &str) -> Value {
    let blocks: Vec<_> = solo.blocks.iter().map(|run| block(data, run)).collect();
    let access = match solo.access {
        Access::Blocked => "blocked",
        Access::OnBreak => "break",
        Access::Over => "over",
    };
    json!({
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

fn block(data: &Data, block: &Running) -> Value {
    let span = block.span();
    let choices = choices(data, block, Pass::Elsewhere);
    let about = match choices.about {
        About::Say(words) => json!({ "say": words }),
        About::Ask(words) => json!({ "ask": words }),
        About::BreakLength => json!({ "pick": block.pick }),
    };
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
        "lit": lit(span, data.now),
        "time": left(span.until - data.now),
        "under": about_time(block),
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
