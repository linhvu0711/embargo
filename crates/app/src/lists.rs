//! The Lists page, the form for a list, and the button that picks one.

use rune::{
    AutoComplete, Cx, El, HasPopup, Key, KeyEvent, LoopSpec, ScrollSpec, TextEdit, Tx, col, el,
    icon, row, text,
};

use crate::icons;
use crate::look::{Look, Ramp, cast, edge, font, shade, title};
use crate::marks::{self, item_icon};
use crate::model::{Data, Item, List, ListId};
use crate::parts::{self, Kind};
use crate::window::{self, FORM_WIDTH, Foot, Sheet, Window};

/// More items than this show as a number.
const PICTURES: usize = 6;

/// The button that picks a list, on the start card and in a form.
pub const IN_PLACE: &str = "quick-list";
pub const IN_SHEET: &str = "sheet-list";

/// Sites to suggest.
const SITES: [&str; 14] = [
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

/// Apps a person looks for and can't block, and why.
const NEVER: [(&str, &str); 3] = [
    (
        "finder",
        "Finder can't be blocked. You need it to use your Mac.",
    ),
    (
        "system settings",
        "System Settings can't be blocked. You need it to use your Mac.",
    ),
    ("embargo", "Embargo can't be blocked."),
];

pub fn page(window: &Window, look: &Look) -> El {
    let data = &window.data;
    if data.lists.is_empty() {
        let words = "A list holds the apps and sites you want to block together.";
        let new = parts::button(look, Kind::Main, Some(&icons::PLUS), "New list")
            .key("new-list")
            .on_press(|window: &mut Window| window.open_list(ListId::NEW));
        let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
        return window::page(
            "Lists",
            None,
            parts::empty(look, tile, "No lists yet", words, new),
        );
    }
    let new = parts::icon_button(look, Kind::Main, &icons::PLUS, "New list")
        .key("new-list")
        .on_press(|window: &mut Window| window.open_list(ListId::NEW));
    let cards = data.lists.iter().map(|list| {
        let lifted = window.pointed_list == Some(list.id);
        card(list, data, look, lifted)
    });
    let grid = el().gap(14.0).equal_columns(2).children(cards);
    window::page("Lists", Some(new), grid)
}

/// In a form that needs a list. It comes back to that form.
pub(crate) fn new_button(look: &Look, kind: Kind) -> El {
    parts::button(look, kind, None, "New list")
        .key("sheet-new-list")
        .on_press(|window: &mut Window| window.open_list(ListId::NEW))
}

/// The button that picks a list. It opens the menu below.
pub(crate) fn select(window: &Window, look: &Look, key: &str, chosen: Option<ListId>) -> El {
    let chosen = match chosen.and_then(|id| window.data.list(id)) {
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

/// Every list, under that button.
pub(crate) fn menu(window: &Window, look: &Look, cx: &Cx<Window>) -> El {
    let key = if window.sheets.is_empty() {
        IN_PLACE
    } else {
        IN_SHEET
    };
    let chosen = window.chosen_list();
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
        .modal(true, Window::dismiss)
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
        .on_press(move |window: &mut Window| window.open_list(id))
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

pub struct ListForm {
    id: ListId,
    pub name: TextEdit,
    items: Vec<Item>,
    pub search: TextEdit,
    /// What the search found is open, and this line of it is lit.
    pub found: Option<usize>,
}

impl ListForm {
    pub fn new(data: &Data, id: ListId) -> Self {
        let old = data.list(id);
        Self {
            id,
            name: TextEdit::new(old.map_or("", |list| &list.name)),
            items: old.map_or(Vec::new(), |list| list.items.clone()),
            search: TextEdit::new(""),
            found: None,
        }
    }

    pub fn changed(&self, data: &Data) -> bool {
        let old = Self::new(data, self.id);
        self.name.text != old.name.text
            || self.items.len() != old.items.len()
            || self.items.iter().any(|item| !old.items.contains(item))
    }

    /// The list, or what is still missing.
    pub(crate) fn list(&self) -> Result<List, &'static str> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err("Give it a name.");
        }
        if self.items.is_empty() {
            return Err("Add at least one app or site.");
        }
        Ok(List {
            id: self.id,
            name: name.into(),
            items: self.items.clone(),
        })
    }

    /// The items to add, or why there is none.
    fn results(&self, data: &Data) -> Result<Vec<Item>, String> {
        let words = self.search.text.trim().to_lowercase();
        let site = as_site(&words);
        let apps = data
            .apps
            .iter()
            .filter(|app| app.name.to_lowercase().contains(&words))
            .map(|app| Item::App(app.id.clone()));
        let sites = SITES
            .iter()
            .filter(|site| !words.is_empty() && site.contains(&words))
            .map(|site| Item::Site((*site).into()))
            .filter(|item| Some(item) != site.as_ref());
        let all = site.iter().cloned().chain(apps).chain(sites);
        let (had, mut new): (Vec<_>, Vec<_>) = all.partition(|item| self.items.contains(item));
        if !words.is_empty() {
            new.truncate(RESULTS);
        }
        if !new.is_empty() {
            return Ok(new);
        }
        let never = NEVER.iter().find(|(name, _)| name.starts_with(&words));
        Err(match (never, had.first()) {
            (Some((_, why)), _) if words.len() > 2 => (*why).into(),
            (_, Some(item)) => format!("{} is already in this list.", data.name(item)),
            _ if data.apps.is_empty() => String::new(),
            _ => "Nothing found. For a site, type its address, like youtube.com.".into(),
        })
    }

    fn add(&mut self, item: Item) {
        self.items.insert(0, item);
        self.search.replace_text("");
        self.found = None;
    }

    /// The keys of a search. The rest is typing.
    fn on_key(&mut self, data: &Data, key: &Key, tx: &mut Tx) -> bool {
        let Some(lit) = self.found else {
            if *key != Key::Down {
                return false;
            }
            self.found = Some(0);
            return true;
        };
        let mut results = self.results(data).unwrap_or_default();
        match key {
            Key::Down if lit + 1 < results.len() => self.light(lit + 1, tx),
            Key::Up if lit > 0 => self.light(lit - 1, tx),
            Key::Enter if lit < results.len() => self.add(results.swap_remove(lit)),
            // Nothing above or below, and nothing to add.
            Key::Down | Key::Up | Key::Enter => (),
            Key::Tab => {
                self.found = None;
                return false;
            }
            _ => return false,
        }
        true
    }

    fn light(&mut self, line: usize, tx: &mut Tx) {
        self.found = Some(line);
        tx.scroll_into_view(result_key(line));
    }
}

/// "https://www.youtube.com/watch" is the site "youtube.com".
fn as_site(typed: &str) -> Option<Item> {
    let address = typed.split_once("://").map_or(typed, |(_, rest)| rest);
    let address = address.strip_prefix("www.").unwrap_or(address);
    let address = address.split(['/', '?', '#', ':']).next()?;
    let (name, end) = address.rsplit_once('.')?;
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    let fits = name
        .split('.')
        .all(|part| !part.is_empty() && part.chars().all(allowed))
        && end.len() >= 2
        && end.chars().all(|letter| letter.is_ascii_alphabetic());
    fits.then(|| Item::Site(address.into()))
}

fn result_key(line: usize) -> String {
    format!("result-{line}")
}

/// The open form for a list.
fn form(window: &mut Window) -> Option<&mut ListForm> {
    match window.sheets.last_mut() {
        Some(Sheet::List(form)) => Some(form),
        _ => None,
    }
}

pub(crate) fn sheet(window: &Window, form: &ListForm, look: &Look) -> El {
    let data = &window.data;
    let old = data.list(form.id);
    let holders: Vec<_> = data.holders(form.id).collect();
    let note = holders.first().map(|first| {
        let names: Vec<_> = holders.iter().map(|run| run.name.as_str()).collect();
        let last = holders.iter().fold(
            first.end,
            |last, run| if run.end > last { run.end } else { last },
        );
        let words = format!(
            "{} is using this list. Until {} you can add to it, not take away.",
            names.join(" and "),
            last.clock()
        );
        parts::note(look, first.level.icon(), &words).key("note")
    });
    let weight = if form.name.text.is_empty() {
        400.0
    } else {
        600.0
    };
    let name = parts::large_field(look, &form.name, "List name", "List name")
        .key("name")
        .font(font(15.0, weight, 20.0))
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.name));
    let name = if old.is_none() {
        name.autofocus()
    } else {
        name
    };

    // An item it had can't go while a block holds it.
    let fixed = old.filter(|_| !holders.is_empty());
    let items = form.items.iter().map(|item| {
        let stays = fixed.is_some_and(|list| list.items.contains(item));
        item_row(item, stays, data, look)
    });
    let items = if form.items.is_empty() {
        col().px(16.0).py(28.0).items_center().child(
            text("Nothing here yet")
                .font(font(13.0, 400.0, 20.0))
                .color(look.text2),
        )
    } else {
        el().equal_columns(2).gap(2.0).children(items)
    };
    let items = parts::card(look).child(
        col()
            .key("items")
            .max_h(252.0)
            .padding(7.0)
            .scroll(ScrollSpec::default())
            .child(items),
    );
    let body = col()
        .children(note)
        .child(name)
        .child(search(form, look))
        .child(items);

    let missing = form.list().err();
    let delete = old.map(|_| {
        let held = !holders.is_empty();
        parts::off_when(held, parts::delete_button(look))
    });
    let save = parts::button(look, Kind::Main, None, "Save")
        .key("save")
        .on_press(Window::save_list);
    let foot = Foot {
        delete,
        missing,
        save: Some(parts::off_when(missing.is_some(), save)),
    };
    let title = if old.is_some() {
        "Edit list"
    } else {
        "New list"
    };
    window::sheet(look, title, body, foot)
}

fn item_row(item: &Item, stays: bool, data: &Data, look: &Look) -> El {
    let name = data.name(item);
    let remove = (!stays).then(|| {
        let item = item.clone();
        parts::remove_button(look, &format!("Remove {name}"))
            .key("remove")
            .on_press(move |window: &mut Window| {
                if let Some(form) = form(window) {
                    form.items.retain(|kept| *kept != item);
                }
            })
    });
    row()
        .key(format!("item-{name}"))
        .min_h(44.0)
        .px(6.0)
        .py(3.0)
        .gap(9.0)
        .items_center()
        .radius(12.0)
        .hover_fill(look.hover)
        .child(item_icon(item, &data.apps, marks::MIDDLE))
        .child(
            text(name)
                .font(font(13.0, 500.0, 20.0))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(remove)
}

const SEARCH: &str = "search";

/// The one field that finds apps and sites.
fn search(form: &ListForm, look: &Look) -> El {
    let open = |window: &mut Window| {
        if let Some(form) = self::form(window) {
            form.found = Some(0);
        }
    };
    let found = form.found.is_some();
    let hint = "Add an app, or a site like youtube.com";
    let field = parts::large_field(look, &form.search, "Add an app or a site", hint)
        .key(SEARCH)
        .pl(38.0)
        .auto_complete(AutoComplete::List)
        .has_popup(HasPopup::Listbox)
        .expanded(found)
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.search))
        .on_input_change(move |window: &mut Window, _: &mut Tx| open(window))
        .on_input_press(move |window: &mut Window, _, _: &mut Tx| {
            open(window);
            false
        })
        .on_focus_change(move |window: &mut Window, focused, _: &mut Tx| {
            if focused {
                open(window);
            }
        })
        .on_key_preview(move |window: &mut Window, event: &KeyEvent, tx: &mut Tx| {
            // Left to the sheet, Esc would also end the typing.
            if found && event.key == Key::Escape {
                window.dismiss();
                return true;
            }
            let Window { data, sheets, .. } = window;
            match sheets.last_mut() {
                Some(Sheet::List(form)) => form.on_key(data, &event.key, tx),
                _ => false,
            }
        });
    let field = match form.found {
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
    let Some(Sheet::List(form)) = window.sheets.last() else {
        return None;
    };
    let lit = form.found?;
    Some([beside_results(), results(form, lit, &window.data, look)])
}

/// Takes the click that closes the results, over the whole window.
fn beside_results() -> El {
    el().key("beside-results")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .anchored_backdrop(SEARCH)
        .a11y_hidden()
        .preserve_focus_on_press(true)
        .on_press(Window::dismiss)
}

fn results(form: &ListForm, lit: usize, data: &Data, look: &Look) -> El {
    let (items, words) = match form.results(data) {
        Ok(items) => (items, String::new()),
        Err(words) => (Vec::new(), words),
    };
    let lines = items.into_iter().enumerate().map(|(n, item)| {
        let kind = match item {
            Item::App(_) => "App",
            Item::Site(_) => "Site",
        };
        let picture = item_icon(&item, &data.apps, marks::SMALL);
        parts::result(look, picture, data.name(&item), kind, n == lit)
            .key(result_key(n))
            .on_press(move |window: &mut Window| {
                if let Some(form) = self::form(window) {
                    form.add(item.clone());
                }
            })
    });
    let words = (!words.is_empty()).then(|| {
        text(words)
            .font(font(13.0, 400.0, 20.0))
            .color(look.text2)
            .wrap()
            .px(10.0)
            .py(9.0)
    });
    parts::choices(look, SEARCH)
        .key("results")
        .label("Apps and sites")
        .w(FORM_WIDTH)
        .children(lines)
        .children(words)
        .children(data.apps.is_empty().then(|| apps_are_coming(look)))
}

/// Grey lines where the apps will be.
fn apps_are_coming(look: &Look) -> El {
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
    let lines = [0.38, 0.54, 0.3, 0.46].map(|width| {
        let bar = el().h(10.0).radius(5.0).fill(look.fill_hover);
        row()
            .h(36.0)
            .px(10.0)
            .gap(11.0)
            .items_center()
            .looping(LoopSpec::opacity(2.6, 0.0, 1.0, 0.45))
            .child(el().size(22.0, 22.0).radius(7.0).fill(look.fill_hover))
            .child(bar.w(width * (FORM_WIDTH - 32.0)))
    });
    col().child(words).children(lines)
}
