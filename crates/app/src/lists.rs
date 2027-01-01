//! The Lists page.

use rune::{Cx, El, Tx, col, el, icon, row, text};

use crate::icons;
use crate::look::{Look, Ramp, cast, edge, font, shade, title};
use crate::marks::{self, item_icon};
use crate::model::{Data, List, ListId};
use crate::parts::{self, Kind};
use crate::window::{self, Window};

/// More items than this show as a number.
const PICTURES: usize = 6;

pub fn page(window: &Window, look: &Look) -> El {
    let data = &window.data;
    if data.lists.is_empty() {
        let words = "A list holds the apps and sites you want to block together.";
        let new = parts::button(look, Kind::Main, Some(&icons::PLUS), "New list");
        let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
        return window::page(
            "Lists",
            None,
            parts::empty(look, tile, "No lists yet", words, new),
        );
    }
    let new = parts::icon_button(look, Kind::Main, &icons::PLUS, "New list");
    let cards = data.lists.iter().map(|list| {
        let lifted = window.pointed_list == Some(list.id);
        card(list, data, look, lifted)
    });
    let grid = el().gap(14.0).equal_columns(2).children(cards);
    window::page("Lists", Some(new), grid)
}

/// The button that picks a list. It opens the menu below.
pub fn select(window: &Window, look: &Look, key: &str, chosen: Option<&List>) -> El {
    let chosen = match chosen {
        Some(list) => row()
            .gap(9.0)
            .items_center()
            .child(pictures(list, &window.data, 3, marks::SMALL))
            .child(
                text(list.name.as_str())
                    .font(font(13.0, 600.0, 20.0))
                    .shrink()
                    .truncate(),
            ),
        None => text("Pick a list")
            .font(font(13.0, 600.0, 20.0))
            .color(look.text2),
    };
    parts::select(look, chosen, window.list_menu)
        .key(key)
        .on_press(|window: &mut Window| window.list_menu = true)
}

/// Every list, under the button with this key.
pub fn menu(
    window: &Window,
    look: &Look,
    cx: &Cx<Window>,
    key: &str,
    chosen: Option<ListId>,
) -> El {
    let [width, _] = cx.layout_size(key).unwrap_or_default();
    let options = window.data.lists.iter().map(|list| {
        let id = list.id;
        let pictures = pictures(list, &window.data, 3, marks::SMALL);
        parts::option(look, pictures, &list.name, chosen == Some(id))
            .key(format!("option-{}", id.0))
            .on_press(move |window: &mut Window| window.pick_list(id))
    });
    parts::menu(look, key, width)
        .label("Lists")
        .modal(true, |window: &mut Window| window.list_menu = false)
        .children(options)
}

/// The first few items of a list.
pub fn pictures(list: &List, data: &Data, count: usize, size: marks::Size) -> El {
    let pictures = list
        .items
        .iter()
        .take(count)
        .map(|item| item_icon(item, &data.apps, size));
    marks::stack(pictures, 7.0)
}

fn card(list: &List, data: &Data, look: &Look, lifted: bool) -> El {
    let id = list.id;
    let counts = list.counts();
    let pictures = list
        .items
        .iter()
        .take(PICTURES)
        .map(|item| item_icon(item, &data.apps, marks::LARGE));
    let more = list.items.len().saturating_sub(PICTURES);
    let names: Vec<_> = data
        .scheduled
        .iter()
        .filter(|block| block.list == id)
        .map(|block| block.name.as_str())
        .collect();
    let when = if names.is_empty() {
        "Not scheduled".into()
    } else {
        names.join(" and ")
    };
    let small = |words: &str| text(words).font(font(12.5, 400.0, 18.0)).color(look.text2);

    let in_use = data
        .holders(id)
        .next()
        .map(|block| parts::running_tag(&block.tone(), "In use"));
    let mut top = row()
        .gap(8.0)
        .items_center()
        .child(marks::stack(pictures, 9.0));
    if more > 0 {
        top = top.child(
            text(format!("+{more}"))
                .font(font(13.0, 600.0, 20.0))
                .color(look.text2),
        );
    }
    let card = col()
        .key(format!("list-{}", id.0))
        .role("button")
        .label(format!("{}, {counts}", list.name))
        .gap(12.0)
        .padding(18.0)
        .radius(20.0)
        .fill(look.card)
        .on_hover_change(move |window: &mut Window, over, _: &mut Tx| {
            window.pointed_list = over.then_some(id);
        })
        .child(top)
        .child(
            col()
                .gap(3.0)
                .child(
                    row()
                        .gap(8.0)
                        .h(22.0)
                        .items_center()
                        .child(
                            text(list.name.as_str())
                                .font(title(17.0, 700.0, 22.0))
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .children(in_use),
                )
                .child(small(&counts))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(icon(&icons::CALENDAR, 14.0).color(look.text2))
                        .child(small(&when).truncate()),
                ),
        );
    if lifted {
        card.offset(0.0, -2.0)
            .box_shadow(edge(0.5, look.edge))
            .box_shadow(cast(10.0, 26.0, shade(0.13)))
    } else {
        look.raise(card)
    }
}
