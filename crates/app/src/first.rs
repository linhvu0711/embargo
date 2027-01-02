//! The first run: the first list, and then the browsers. It stands in place of
//! the side bar and the page.

use embargo_core::{FirstRun, FirstStep, Request};
use rune::{Align, Color, El, ScrollSpec, TextEdit, TextWrap, Tx, col, el, icon, row, text};

use crate::acts::Acts;
use crate::card;
use crate::icons;
use crate::lists;
use crate::look::{Look, Tone, font, title};
use crate::marks::{self, item_icon};
use crate::model::{App, Data, Item, ListId, ScheduledId};
use crate::parts::{self, Kind};
use crate::permits::{self, Browser, Sight};
use crate::ring::BLOCKS;
use crate::search;
use crate::window::{self, Line, Page, Window};

/// The window of the first run, and the one after it.
pub(crate) const SMALL: (f32, f32) = (860.0, 620.0);
pub(crate) const LARGE: (f32, f32) = (920.0, 760.0);

/// The list starts with the first few of these that are on the Mac.
const APPS: [&str; 8] = [
    "com.hnc.Discord",
    "com.vng.zalo",
    "com.apple.MobileSMS",
    "com.automattic.beeper.desktop",
    "net.whatsapp.WhatsApp",
    "ru.keepcoder.Telegram",
    "com.apple.news",
    "com.apple.TV",
];
const APPS_SHOWN: usize = 4;
const SITES: [&str; 6] = [
    "youtube.com",
    "x.com",
    "instagram.com",
    "facebook.com",
    "reddit.com",
    "tiktok.com",
];

const PANE: f32 = 352.0;
const MARGIN: f32 = 28.0;
/// The room beside a card for its shadow.
const SHADOW: f32 = 8.0;
/// What the right side can be wide.
pub(crate) const SIDE_WIDTH: f32 = SMALL.0 - PANE - 2.0 * MARGIN;
const SCENE: f32 = 330.0;
const ORBS: [f32; 2] = [286.0, 410.0];
/// Where the items stand, from the middle of the ring.
const PLACES: [card::Place; 10] = [
    (-108.0, -92.0, marks::LARGE),
    (108.0, -92.0, marks::LARGE),
    (-134.0, -14.0, marks::MIDDLE),
    (134.0, -14.0, marks::MIDDLE),
    (-108.0, 68.0, marks::LARGE),
    (108.0, 68.0, marks::LARGE),
    (-40.0, -138.0, marks::MIDDLE),
    (40.0, -138.0, marks::MIDDLE),
    (-42.0, 118.0, marks::MIDDLE),
    (42.0, 118.0, marks::MIDDLE),
];

/// What the person can untick: what they added, and then the ready-made ones.
fn items(data: &Data, first: &FirstRun) -> Vec<Item> {
    let here = |id: &str| data.apps.iter().any(|app| app.here && app.id == id);
    let apps = first.added_apps.iter().filter(|id| here(id));
    let apps = apps.map(|id| Item::App(id.clone()));
    let sites = first
        .added_sites
        .iter()
        .map(|site| Item::Site(site.clone()));
    let mut items: Vec<_> = apps.chain(sites).collect();
    let apps = APPS.into_iter().filter(|id| here(id)).take(APPS_SHOWN);
    let apps = apps.map(|id| Item::App(id.into()));
    let sites = SITES.map(|site| Item::Site(site.into()));
    for item in apps.chain(sites) {
        if !items.contains(&item) {
            items.push(item);
        }
    }
    items
}

/// An item as the saved file names it.
fn name_of(item: &Item) -> &String {
    match item {
        Item::App(id) => id,
        Item::Site(address) => address,
    }
}

fn ticked(data: &Data, first: &FirstRun) -> Vec<Item> {
    let mut items = items(data, first);
    items.retain(|item| !first.left_out.contains(name_of(item)));
    items
}

/// What the first list would have now. `None` when its step is not open.
pub(crate) fn on_list(data: &Data) -> Option<Vec<Item>> {
    let first = data.first_run.as_ref()?;
    (first.step == FirstStep::List).then(|| ticked(data, first))
}

impl Window {
    /// The name that the person typed for the first list, as it was kept.
    pub(crate) fn fill_first_name(&mut self) {
        if let Some(first) = &self.data.first_run {
            self.first_name = TextEdit::new(first.name.as_str());
        }
    }

    fn tick(&mut self, item: &Item) {
        let name = name_of(item);
        self.keep_first_run(|_, first| {
            if first.left_out.contains(name) {
                first.left_out.retain(|one| one != name);
            } else {
                first.left_out.push(name.clone());
            }
        });
    }

    /// One that is there gets its tick back.
    pub(crate) fn add_to_first(&mut self, item: Item) {
        self.keep_first_run(|data, first| {
            first.left_out.retain(|one| one != name_of(&item));
            if items(data, first).contains(&item) {
                return;
            }
            match item {
                Item::App(id) => first.added_apps.insert(0, id),
                Item::Site(address) => first.added_sites.insert(0, address),
            }
        });
    }

    fn keep_first_run(&mut self, change: impl FnOnce(&Data, &mut FirstRun)) {
        let Some(mut first) = self.data.first_run.clone() else {
            return;
        };
        change(&self.data, &mut first);
        self.ask(Request::KeepFirstRun {
            name: self.first_name.text.clone(),
            left_out: first.left_out,
            added_apps: first.added_apps,
            added_sites: first.added_sites,
        });
    }

    /// Opens the form for the first block, with the first list in it.
    fn end_first_run(&mut self, open: impl FnOnce(&mut Self)) {
        let made = self
            .data
            .first_run
            .as_ref()
            .and_then(|first| first.made.as_ref());
        let list = made.map(|made| ListId(made.list.0));
        if self.ask(Request::FirstStep(FirstStep::Done)).is_none() {
            return;
        }
        self.page = Page::Blocks;
        open(self);
        // Terminal may have made a list before this one.
        if let Some(list) = list.filter(|list| self.data.list(*list).is_some())
            && self.chosen_list() != Some(list)
        {
            self.pick_list(list);
        }
    }

    fn make_first_list(&mut self) {
        if let Some(first) = &self.data.first_run {
            let choice = lists::choice(self.first_name.text.trim(), &ticked(&self.data, first));
            if self.ask(Request::FirstList(choice)).is_some() {
                self.ask_macos(permits::Ask::Look);
            }
        }
    }
}

pub(crate) fn view(window: &Window, first: &FirstRun, look: &Look) -> El {
    let (pane, side) = if first.step == FirstStep::List {
        let items = ticked(&window.data, first);
        let caption = "Embargo keeps these out while you work.";
        (
            pane(&window.data.apps, &items, BLOCKS, caption),
            first_list(window, first, look),
        )
    } else {
        (browsers_pane(window), browsers(window, look))
    };
    row().w_full().h_full().child(pane).child(side)
}

/// The ring is lit as far as macOS lets Embargo look.
fn browsers_pane(window: &Window) -> El {
    let browsers = &window.permits.browsers;
    let (apps, items): (Vec<_>, Vec<_>) = browsers
        .iter()
        .map(|browser| (picture(window, browser), Item::App(browser.id.clone())))
        .unzip();
    let allowed = browsers.iter().filter(|one| one.sight == Sight::Allowed);
    let part = allowed.count() as f32 / browsers.len().max(1) as f32;
    let lit = (part * f32::from(BLOCKS)).round() as u8;
    pane(&apps, &items, lit, "It works in every browser you use.")
}

/// The browser as an app, also before Embargo found the apps on this Mac.
fn picture(window: &Window, browser: &Browser) -> App {
    let mut apps = window.data.apps.iter();
    App {
        id: browser.id.clone(),
        name: browser.name.clone(),
        icon: apps
            .find(|app| app.id == browser.id)
            .and_then(|app| app.icon.clone()),
        here: true,
    }
}

/// The left side, with the ring and what it is about.
fn pane(apps: &[App], items: &[Item], lit: u8, caption: &str) -> El {
    let ring = card::wall_of(&Tone::hard(), 170.0, lit, false, card::EDGE);
    let scene = card::scene(SCENE, items, &PLACES, apps)
        .child(card::middle(ring))
        .child(card::middle(parts::logo(66.0)));
    let caption = text(caption)
        .role("heading")
        .font(title(15.0, 600.0, 20.0))
        .color(Color::WHITE)
        .opacity(0.95)
        .wrap()
        .text_wrap(TextWrap::Balance)
        .align(Align::Center)
        .max_w(250.0);
    let content = col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .clip_rounded(0.0)
        .padding(20.0)
        .center()
        .child(
            col()
                .w_full()
                .children(card::orbs(ORBS, SCENE / 2.0))
                .child(scene),
        )
        .child(caption);
    card::backdrop(&Tone::brand(), 0.0, [PANE, SMALL.1])
        .w(PANE)
        .h_full()
        .child(content)
}

fn first_list(window: &Window, first: &FirstRun, look: &Look) -> El {
    let data = &window.data;
    let picks = items(data, first).into_iter().map(|item| {
        let on = !first.left_out.contains(name_of(&item));
        pick(item, on, data, look)
    });
    let weight = if window.first_name.text.is_empty() {
        400.0
    } else {
        600.0
    };
    let name = parts::large_field(look, &window.first_name, "List name", "")
        .key("first-name")
        .font(font(14.0, weight, 20.0))
        .grow(1.0)
        .on_edit(|window: &mut Window| &mut window.first_name)
        .on_input_change(|window: &mut Window, _: &mut Tx| window.keep_first_run(|_, _| ()));
    let name = row()
        .gap(14.0)
        .items_center()
        .child(text("List name").font(font(13.0, 600.0, 20.0)))
        .child(name);
    let ticked = ticked(data, first);
    let missing = window.first_search.not_found(data, &ticked);
    let missing = missing.map(|refusal| Line::missing(refusal.to_string()));
    let ready = !data.looking
        && missing.is_none()
        && !ticked.is_empty()
        && !window.first_name.text.trim().is_empty();
    let next = parts::large_button(look, Kind::Main, None, "Continue")
        .key("continue")
        .on_press(Window::make_first_list);
    side(
        look,
        "What pulls you away?",
        "Your first list. Untick what you want to keep, or add more.",
    )
    .child(search::field(&window.first_search, look))
    .child(
        col()
            .key("picks")
            // The scroll cuts what is past its edge, so it has room for a card's shadow.
            .w(SIDE_WIDTH + 2.0 * SHADOW)
            .px(SHADOW)
            .self_center()
            .min_h(0.0)
            .shrink()
            .scroll(ScrollSpec::default())
            .child(el().equal_columns(2).gap(8.0).children(picks)),
    )
    .child(name)
    .child(foot(
        window::refusal(window).or(missing),
        look,
        row()
            .child(steps(look, FirstStep::List))
            .child(parts::off_when(!ready, next).default_button()),
    ))
}

fn browsers(window: &Window, look: &Look) -> El {
    let rows = window.permits.browsers.iter().enumerate().map(|(n, one)| {
        let line = browser(window, one, look);
        if n == 0 {
            line
        } else {
            line.child(parts::row_line(look, parts::BESIDE_TILE))
        }
    });
    let rows = parts::card(look)
        .key("browsers")
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec::default())
        .children(rows);
    let back = parts::back_button(look).on_press(|window: &mut Window| {
        window.ask(Request::FirstStep(FirstStep::List));
    });
    let schedule = parts::large_button(look, Kind::Plain, Some(&icons::CALENDAR), "Schedule one")
        .key("schedule")
        .on_press(|window: &mut Window| {
            window.end_first_run(|window| window.open_block(ScheduledId::NEW))
        });
    let start = parts::large_button(look, Kind::Main, Some(&icons::PLAY), "Start a block")
        .key("start")
        .on_press(|window: &mut Window| window.end_first_run(Window::open_start));
    side(
        look,
        "Let Embargo see which site is open",
        "macOS asks once for each browser. Embargo only looks at the address, and never saves it.",
    )
    .child(rows)
    .child(foot(
        window::refusal(window),
        look,
        row()
            .child(back)
            .child(steps(look, FirstStep::Browsers))
            .child(schedule)
            .child(start.default_button()),
    ))
}

fn browser(window: &Window, browser: &Browser, look: &Look) -> El {
    let about = match browser.sight {
        Sight::NotAsked | Sight::Allowed => None,
        Sight::Refused => Some("Not allowed, so all of it is blocked when a block has sites."),
        Sight::CantSay => {
            Some("Can’t show its page, so all of it is blocked when a block has sites.")
        }
    };
    let about = about.map(|about| {
        text(about)
            .font(font(12.0, 400.0, 17.0))
            .color(look.text2)
            .wrap()
    });
    let kind = if browser.sight == Sight::NotAsked {
        Kind::Main
    } else {
        Kind::Plain
    };
    let end = if browser.sight == Sight::Allowed {
        Some(parts::allowed(look))
    } else {
        permits::button(window, browser, |words| {
            parts::button(look, kind, None, words)
        })
    };
    let item = Item::App(browser.id.clone());
    row()
        .min_h(60.0)
        .px(16.0)
        .py(10.0)
        .gap(13.0)
        .items_center()
        .child(item_icon(&item, &[picture(window, browser)], marks::MIDDLE))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(&browser.name).font(font(14.0, 600.0, 20.0).tracking(-0.07)))
                .children(about),
        )
        .children(end)
}

/// The right side, without what the person does there.
fn side(look: &Look, heading: &str, about: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .pt(30.0)
        .px(MARGIN)
        .pb(24.0)
        .gap(16.0)
        .child(
            col()
                .gap(7.0)
                .child(
                    text(heading)
                        .role("heading")
                        .font(title(27.0, 700.0, 32.0))
                        .wrap(),
                )
                .child(
                    text(about)
                        .font(font(14.0, 400.0, 20.0))
                        .color(look.text2)
                        .wrap(),
                ),
        )
}

/// At the bottom, with why the person can't go on above it.
fn foot(line: Option<Line>, look: &Look, foot: El) -> El {
    let line = line.map(|line| {
        let role = if line.red { "alert" } else { "status" };
        line.draw(look).role(role)
    });
    col()
        .grow(1.0)
        .gap(10.0)
        .justify_end()
        .children(line)
        .child(foot.gap(10.0).items_center())
}

/// A dot for each step, and a wide one for the open one.
fn steps(look: &Look, open: FirstStep) -> El {
    let dots = [FirstStep::List, FirstStep::Browsers].map(|step| {
        let (width, color) = if step == open {
            (22.0, look.ink)
        } else {
            (7.0, look.off)
        };
        el().size(width, 7.0).radius(3.5).fill(color)
    });
    row().grow(1.0).gap(6.0).children(dots)
}

fn pick(item: Item, on: bool, data: &Data, look: &Look) -> El {
    let name = data.name(&item);
    let tick = el().size(20.0, 20.0).center().radius(10.0);
    let tick = if on {
        tick.fill(look.brand)
            .child(icon(&icons::TICK, 12.0).color(Color::WHITE))
    } else {
        tick.border(1.5, look.off)
    };
    let card = row()
        .h(50.0)
        .pl(8.0)
        .pr(12.0)
        .gap(9.0)
        .items_center()
        .radius(15.0)
        .fill(look.card)
        .child(item_icon(&item, &data.apps, marks::MIDDLE))
        .child(
            text(name)
                .font(font(13.0, 600.0, 20.0))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(tick);
    let card = look.raise(card);
    let card = if on {
        card
    } else {
        card.group_opacity(0.6, 1.0)
    };
    col()
        .key(format!("pick-{}", name_of(&item)))
        .role("checkbox")
        .label(name)
        .checked(on)
        .hover_group()
        .radius(15.0)
        .child(card)
        .on_press(move |window: &mut Window| window.tick(&item))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use embargo_core::{Refusal, Reply, State, Timestamp, View};
    use rune::{Env, Key};

    use super::*;
    use crate::lists::tests::TestMac;
    use crate::view::Rules;

    const NOW: Timestamp = Timestamp(1_805_673_600);

    #[derive(Clone, Default)]
    struct TestRules(Rc<RefCell<State>>);

    impl Rules for TestRules {
        fn ask(&self, request: Request) -> Result<Reply, Refusal> {
            self.0.borrow_mut().answer(request, NOW, &TestMac)
        }

        fn view(&self) -> View {
            self.0.borrow().view(NOW, &TestMac)
        }

        fn use_pass(&self) -> Result<(), Refusal> {
            unreachable!("no block runs")
        }
    }

    #[test]
    fn puts_what_the_person_added_in_the_first_list() {
        // Given
        let rules = TestRules::default();
        let run = || {
            let mut window = Window::open(rules.clone());
            window.data.found(vec![]);
            let env = Env::new(false, 1.0);
            let app = window::spec().with_init(|| window);
            let mut app = app.headless_runtime(SMALL, env);
            app.frame(0.1);
            app
        };
        let mut app = run();
        for site in SITES {
            app.click(&format!("pick-{site}"));
            app.frame(0.1);
        }
        // When
        for site in ["vimeo.com", "x.com"] {
            app.click("search");
            app.key(Key::Text(site.into()).into());
            app.key(Key::Enter.into());
            app.frame(0.1);
        }
        drop(app);
        let mut app = run();
        app.click("continue");
        // Then
        let lists = rules.view().lists;
        let sites: Vec<_> = lists[0].sites.iter().map(|site| site.as_str()).collect();
        assert_eq!(sites, ["vimeo.com", "x.com"]);
    }
}
