//! The field that finds apps and sites to put in a list, in the form for a
//! list and on the first run.

use embargo_core::{NEVER_BLOCKED, Refusal, Site};
use rune::{
    AutoComplete, El, HasPopup, Key, KeyEvent, LoopSpec, TextEdit, Tx, col, el, icon, row, text,
};

use crate::first;
use crate::icons;
use crate::lists::ListForm;
use crate::look::{Look, font};
use crate::marks::{self, item_icon};
use crate::model::{Data, Item};
use crate::parts;
use crate::window::{self, FORM_WIDTH, Sheet, Window};

/// Sites to suggest, the best known first. The first run offers the first few.
pub(crate) const SITES: [&str; 14] = [
    "youtube.com",
    "x.com",
    "instagram.com",
    "facebook.com",
    "reddit.com",
    "tiktok.com",
    "netflix.com",
    "twitch.tv",
    "linkedin.com",
    "news.ycombinator.com",
    "theverge.com",
    "vnexpress.net",
    "threads.net",
    "pinterest.com",
];
/// How many a search shows.
const RESULTS: usize = 6;

/// Why a search has nothing to add.
enum Nothing {
    /// The name of the app.
    CantBlock(&'static str),
    Had(Item),
    /// An app can still come.
    Looking,
    NotFound,
}

#[derive(Default)]
pub struct Search {
    pub typed: TextEdit,
    /// What it found is open, and this line of it is lit.
    pub found: Option<usize>,
}

impl Search {
    /// Typed words that lead to no item, which a person may take for one that
    /// is on the list. `had` is what the list has.
    pub(crate) fn not_found(&self, data: &Data, had: &[Item]) -> Option<Refusal> {
        if self.typed.text.trim().is_empty() {
            return None;
        }
        match self.results(data, had) {
            Err(Nothing::CantBlock(name)) => Some(Refusal::CantBlock(name.into())),
            Err(Nothing::NotFound) => self.typed.text.parse::<Site>().err(),
            _ => None,
        }
    }

    /// The items to add, or why there is none.
    fn results(&self, data: &Data, had: &[Item]) -> Result<Vec<Item>, Nothing> {
        let words = self.typed.text.trim().to_lowercase();
        let site = words.parse::<Site>().ok();
        let site = site.map(|site| Item::Site(site.to_string()));
        let apps = data
            .apps
            .iter()
            .filter(|app| app.here && app.name.to_lowercase().contains(&words))
            .map(|app| Item::App(app.id.clone()));
        let sites = SITES
            .iter()
            .filter(|site| !words.is_empty() && site.contains(&words))
            .map(|site| Item::Site((*site).into()))
            .filter(|item| Some(item) != site.as_ref());
        let all = site.iter().cloned().chain(apps).chain(sites);
        let (had, mut new): (Vec<_>, Vec<_>) = all.partition(|item| had.contains(item));
        if !words.is_empty() {
            new.truncate(RESULTS);
        }
        if !new.is_empty() {
            return Ok(new);
        }
        let never = NEVER_BLOCKED
            .iter()
            .find(|(_, name)| name.to_lowercase().starts_with(&words));
        Err(match (never, had.into_iter().next()) {
            (Some((_, name)), _) if words.len() > 2 => Nothing::CantBlock(name),
            (_, Some(item)) => Nothing::Had(item),
            _ if data.looking => Nothing::Looking,
            _ => Nothing::NotFound,
        })
    }
}

/// The one on the screen, and what its list has.
fn shown(window: &Window) -> Option<(&Search, Vec<Item>)> {
    match window.sheet() {
        Some(Sheet::List(form)) => Some((&form.search, form.items.clone())),
        Some(_) => None,
        None => Some((&window.first_search, first::on_list(&window.data)?)),
    }
}

pub(crate) fn shown_mut(window: &mut Window) -> &mut Search {
    match window.sheets.last_mut().map(|open| &mut open.sheet) {
        Some(Sheet::List(form)) => &mut form.search,
        _ => &mut window.first_search,
    }
}

fn open(window: &mut Window) {
    shown_mut(window).found = Some(0);
}

fn add(window: &mut Window, item: Item) {
    let search = shown_mut(window);
    search.typed.replace_text("");
    search.found = None;
    if window.sheet().is_none() {
        window.add_to_first(item);
    } else {
        window::edit(window, |form: &mut ListForm| form.items.insert(0, item));
    }
}

/// The keys of a search. The rest is typing.
fn on_key(window: &mut Window, key: &Key, tx: &mut Tx) -> bool {
    let Some((search, had)) = shown(window) else {
        return false;
    };
    let Some(lit) = search.found else {
        if *key != Key::Down {
            return false;
        }
        open(window);
        return true;
    };
    let mut results = search.results(&window.data, &had).unwrap_or_default();
    match key {
        // Left to the sheet, Esc would also end the typing.
        Key::Escape => window.dismiss(),
        Key::Down if lit + 1 < results.len() => light(window, lit + 1, tx),
        Key::Up if lit > 0 => light(window, lit - 1, tx),
        Key::Enter if lit < results.len() => add(window, results.swap_remove(lit)),
        // Nothing above or below, and nothing to add.
        Key::Down | Key::Up | Key::Enter => (),
        Key::Tab => {
            shown_mut(window).found = None;
            return false;
        }
        _ => return false,
    }
    true
}

fn light(window: &mut Window, line: usize, tx: &mut Tx) {
    shown_mut(window).found = Some(line);
    tx.scroll_into_view(result_key(line));
}

fn result_key(line: usize) -> String {
    format!("result-{line}")
}

const FIELD: &str = "search";

pub(crate) fn field(search: &Search, look: &Look) -> El {
    let hint = "Add an app, or a site like youtube.com";
    let field = parts::large_field(look, &search.typed, "Add an app or a site", hint)
        .key(FIELD)
        .pl(38.0)
        .auto_complete(AutoComplete::List)
        .has_popup(HasPopup::Listbox)
        .expanded(search.found.is_some())
        .on_edit(|window: &mut Window| &mut shown_mut(window).typed)
        .on_input_change(|window: &mut Window, _: &mut Tx| {
            window.edited();
            open(window);
        })
        .on_input_press(|window: &mut Window, _, _: &mut Tx| {
            open(window);
            false
        })
        .on_focus_change(|window: &mut Window, focused, _: &mut Tx| {
            if focused {
                open(window);
            }
        })
        .on_key_preview(|window: &mut Window, event: &KeyEvent, tx: &mut Tx| {
            on_key(window, &event.key, tx)
        });
    let field = match search.found {
        Some(lit) => field.active_descendant(result_key(lit)),
        None => field,
    };
    col().child(field).child(
        icon(&icons::SEARCH, 16.0)
            .color(look.text2)
            .absolute(12.0, 12.0),
    )
}

/// What the search found, under its field.
pub(crate) fn found(window: &Window, look: &Look) -> Option<[El; 2]> {
    let (search, had) = shown(window)?;
    let lit = search.found?;
    let width = if window.sheet().is_none() {
        first::SIDE_WIDTH
    } else {
        FORM_WIDTH
    };
    let results = search.results(&window.data, &had);
    Some([
        beside_results(),
        draw(results, lit, width, &window.data, look),
    ])
}

/// Takes the click that closes the results, over the whole window.
fn beside_results() -> El {
    el().key("beside-results")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .anchored_backdrop(FIELD)
        .a11y_hidden()
        .preserve_focus_on_press(true)
        .on_press(Window::dismiss)
}

fn draw(
    results: Result<Vec<Item>, Nothing>,
    lit: usize,
    width: f32,
    data: &Data,
    look: &Look,
) -> El {
    let (items, words) = match results {
        Ok(items) => (items, String::new()),
        Err(nothing) => {
            let words = match nothing {
                Nothing::CantBlock(name) => Refusal::CantBlock(name.into()).to_string(),
                Nothing::Had(item) => format!("{} is already in this list.", data.name(&item)),
                Nothing::Looking => String::new(),
                Nothing::NotFound => {
                    "Nothing found. For a site, type its address, like youtube.com.".into()
                }
            };
            (Vec::new(), words)
        }
    };
    let lines = items.into_iter().enumerate().map(|(n, item)| {
        let kind = match item {
            Item::App(_) => "App",
            Item::Site(_) => "Site",
        };
        let picture = item_icon::<Window>(&item, data, marks::SMALL);
        parts::result(look, picture, data.name(&item), kind, n == lit)
            .key(result_key(n))
            .on_press(move |window: &mut Window| add(window, item.clone()))
    });
    let words = (!words.is_empty()).then(|| {
        text(words)
            .font(font(13.0, 400.0, 20.0))
            .color(look.text2)
            .wrap()
            .px(10.0)
            .py(9.0)
    });
    parts::choices(look, FIELD)
        .key("results")
        .label("Apps and sites")
        .w(width)
        .children(lines)
        .children(words)
        .children(data.looking.then(|| apps_are_coming(width, look)))
}

/// Grey lines where the apps will be.
fn apps_are_coming(width: f32, look: &Look) -> El {
    let words = row()
        .role("status")
        .pt(9.0)
        .px(10.0)
        .pb(7.0)
        .gap(9.0)
        .items_center()
        .child(
            icon(&icons::SPIN, 16.0)
                .color(look.focus)
                .looping(LoopSpec::rotation(0.9)),
        )
        .child(
            text("Looking for the apps on your Mac…")
                .font(font(13.0, 500.0, 20.0))
                .color(look.text2),
        );
    let lines = [0.38, 0.54, 0.3, 0.46].map(|part| {
        let bar = el().h(10.0).radius(5.0).fill(look.fill_hover);
        row()
            .h(36.0)
            .px(10.0)
            .gap(11.0)
            .items_center()
            .looping(LoopSpec::opacity(2.6, 0.0, 1.0, 0.45))
            .child(el().size(22.0, 22.0).radius(7.0).fill(look.fill_hover))
            .child(bar.w(part * (width - 32.0)))
    });
    col().child(words).children(lines)
}
