//! The Blocks page.

use rune::{El, col, el, row, text};

use crate::look::{self, Look, Ramp, font, title};
use crate::model::Level;
use crate::parts::{self, Kind};
use crate::ring::ring;
use crate::time::length;
use crate::window::{self, Window};
use crate::{card, icons, lists, schedule};

/// The button on the start card that picks a list.
pub const LIST: &str = "quick-list";

/// In minutes. The ring is full at the last one.
const LENGTHS: [u16; 4] = [25, 60, 120, 240];

/// `width` is the page's.
pub fn page(window: &Window, look: &Look, width: f32) -> El {
    let data = &window.data;
    let new = || parts::button(look, Kind::Main, Some(&icons::PLAY), "Start a block");
    let top = match &data.running[..] {
        [] if data.lists.is_empty() => no_lists(look).key("no-lists"),
        [] => start_card(window, look).key("start-card"),
        [block] => card::large(data, block, look, width),
        blocks => el().gap(10.0).equal_rows(blocks.len()).children(
            blocks
                .iter()
                .map(|block| card::small(data, block, look, width)),
        ),
    };
    let body = col()
        .child(top)
        .child(schedule::section(window, look, width).key("scheduled"));
    window::page("Blocks", (!data.running.is_empty()).then(new), body)
}

fn no_lists(look: &Look) -> El {
    let words = "Make a list of what pulls you away. Then start a block.";
    let new = parts::button(look, Kind::Main, Some(&icons::PLUS), "New list");
    let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
    parts::empty(look, tile, "Nothing is blocked", words, new)
}

/// Starts a block in place.
fn start_card(window: &Window, look: &Look) -> El {
    let (minutes, level) = (window.quick.minutes, window.quick.level);
    let tone = level.tone();
    let small = |words: &str| text(words).color(look.text2);

    let next = window
        .data
        .scheduled
        .iter()
        .filter(|block| block.on)
        .filter_map(|block| Some((block.next_start(window.data.now)?, &block.name)))
        .min_by_key(|(start, _)| start.0);
    let about = match next {
        Some((start, name)) => {
            let day = start.day_word(window.data.now);
            format!("{name} starts {day} at {}.", start.clock())
        }
        None => "Start a block when you want to focus.".into(),
    };
    let heading = col()
        .gap(2.0)
        .mb(2.0)
        .child(
            text("Nothing is blocked")
                .role("heading")
                .font(title(18.0, 700.0, 24.0)),
        )
        .child(small(&about).font(font(13.0, 400.0, 20.0)).wrap());

    let lengths = LENGTHS.map(|choice| {
        parts::segment(look, &length(choice), choice == minutes)
            .key(format!("length-{choice}"))
            .on_press(move |window: &mut Window| window.quick.minutes = choice)
    });
    let other = parts::segment(look, "Other", false).role("button");
    let levels = Level::ALL.map(|choice| {
        parts::level_segment(look, choice, choice == level)
            .key(choice.name())
            .on_press(move |window: &mut Window| window.quick.level = choice)
    });
    let end = (window.data.now + i64::from(minutes) * 60).clock();
    let (picture, start) = match level {
        Level::Locked => (&icons::LOCKED, format!("Lock until {end}")),
        _ => (&icons::PLAY, format!("Start, until {end}")),
    };
    let start = parts::large_button(look, Kind::Level(tone), picture, &start)
        .key("start")
        .on_press(|window: &mut Window| window.start_quick());
    let form = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(11.0)
        .child(heading)
        .child(lists::select(window, look, LIST, window.quick_list()))
        .child(
            parts::segmented(look, "Length")
                .children(lengths)
                .child(other),
        )
        .child(parts::segmented(look, "Level").children(levels))
        .child(
            small(level.words())
                .font(font(12.0, 400.0, 16.0))
                .wrap()
                .min_h(32.0)
                .mt(-3.0)
                .mx(2.0),
        )
        .child(start);

    let full = f32::from(LENGTHS[LENGTHS.len() - 1]);
    let lit = (f32::from(minutes) / full * 48.0).round().max(4.0) as u8;
    let wall = ring(&tone, 216.0, lit, false, tone.mark, look.fill_hover)
        .center()
        .child(
            col()
                .items_center()
                .gap(6.0)
                .child(text(length(minutes)).font(look::digits(34.0)).nowrap())
                .child(small(&format!("until {end}")).font(font(12.0, 500.0, 15.0))),
        );
    parts::card(look).child(
        row()
            .py(22.0)
            .pr(22.0)
            .pl(26.0)
            .gap(26.0)
            .items_center()
            .child(wall)
            .child(form),
    )
}
