//! The Lists page, the form for a list, and the button that picks one.

use embargo_core::{Choice, Edits, NEVER_BLOCKED, Refusal, Request, Site};
use rune::{
    AutoComplete, Cx, El, HasPopup, Key, KeyEvent, LoopSpec, ScrollSpec, TextEdit, Tx, col, el,
    icon, row, text,
};

use crate::icons;
use crate::look::{Look, Ramp, cast, edge, font, shade, title};
use crate::marks::{self, item_icon};
use crate::model::{Data, Item, List, ListId};
use crate::parts::{self, Kind};
use crate::window::{self, FORM_WIDTH, Foot, Line, Sheet, Window};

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

pub fn page(window: &Window, look: &Look) -> El {
    let data = &window.data;
    if data.lists.is_empty() {
        let words = "A list holds the apps and sites you want to block together.";
        let new = parts::button(look, Kind::Main, Some(&icons::PLUS), "New list")
            .key("new-list")
            .on_press(|window: &mut Window| window.open_list(ListId::NEW));
        let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
        return window::page(
            window,
            look,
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
    window::page(window, look, "Lists", Some(new), grid)
}

/// In a form that needs a list. It comes back to that form.
pub(crate) fn new_button(look: &Look, kind: Kind) -> El {
    parts::button(look, kind, None, "New list")
        .key("sheet-new-list")
        .on_press(|window: &mut Window| window.open_list(ListId::NEW))
}

/// The button that picks a list. `press` opens the menu below.
pub(crate) fn select<S: 'static>(
    data: &Data,
    look: &Look,
    key: &str,
    chosen: Option<ListId>,
    open: bool,
    press: fn(&mut S),
) -> El {
    let chosen = match chosen.and_then(|id| data.list(id)) {
        Some(list) => row()
            .gap(9.0)
            .items_center()
            .child(pictures(list, data, 3, marks::SMALL))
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
    parts::select(look, chosen, open).key(key).on_press(press)
}

/// Every list, under the button with this key.
pub(crate) fn menu<S: 'static>(
    data: &Data,
    look: &Look,
    cx: &Cx<S>,
    button: &str,
    chosen: Option<ListId>,
    pick: fn(&mut S, ListId),
    dismiss: fn(&mut S),
) -> El {
    let [width, _] = cx.layout_size(button).unwrap_or_default();
    let options = data.lists.iter().map(|list| {
        let id = list.id;
        let pictures = pictures(list, data, 3, marks::SMALL);
        parts::option(look, pictures, &list.name, chosen == Some(id))
            .key(format!("option-{}", id.0))
            .on_press(move |screen: &mut S| pick(screen, id))
    });
    parts::menu(look, button, width)
        .label("Lists")
        .modal(true, dismiss)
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
    let names: Vec<_> = data.users(id).map(|block| block.name.as_str()).collect();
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

/// Why a search has nothing to add.
enum Nothing {
    /// The name of the app.
    CantBlock(&'static str),
    Had(Item),
    /// An app can still come.
    Looking,
    NotFound,
}

pub struct ListForm {
    pub(crate) id: ListId,
    /// The name and the items when the form opened.
    was: (String, Vec<Item>),
    pub name: TextEdit,
    items: Vec<Item>,
    pub search: TextEdit,
    /// What the search found is open, and this line of it is lit.
    pub found: Option<usize>,
}

impl ListForm {
    pub fn new(data: &Data, id: ListId) -> Self {
        let was = data
            .list(id)
            .map(|list| (list.name.clone(), list.items.clone()))
            .unwrap_or_default();
        Self {
            id,
            name: TextEdit::new(was.0.as_str()),
            items: was.1.clone(),
            was,
            search: TextEdit::new(""),
            found: None,
        }
    }

    pub(crate) fn is_new(&self) -> bool {
        self.id == ListId::NEW
    }

    pub fn changed(&self) -> bool {
        let (name, items) = &self.was;
        self.name.text != *name
            || !only_in(&self.items, items).is_empty()
            || !only_in(items, &self.items).is_empty()
    }

    /// What to ask for, or what is still missing. Only what the person
    /// changed, since the command can change the list at the same time.
    pub(crate) fn request(&self, data: &Data) -> Result<Request, Line> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err(Line::missing("Give it a name."));
        }
        if let Some(refusal) = self.not_found(data) {
            return Err(Line::missing(refusal.to_string()));
        }
        if self.items.is_empty() {
            return Err(Line::missing("Add at least one app or site."));
        }
        let choice = choice(name, &self.items);
        if self.is_new() {
            let Choice { name, apps, sites } = choice;
            return Ok(Request::NewList { name, apps, sites });
        }
        let (old_name, old_items) = &self.was;
        let edits = Edits::between(&self::choice(old_name, old_items), &choice);
        let list = data.list(self.id).map_or(old_name, |list| &list.name);
        Ok(Request::ChangeList {
            list: list.clone(),
            name: edits.name,
            add_apps: edits.add_apps,
            add_sites: edits.add_sites,
            remove_apps: edits.remove_apps,
            remove_sites: edits.remove_sites,
        })
    }

    /// Typed words that lead to no item, which a person may take for one that
    /// is on the list.
    fn not_found(&self, data: &Data) -> Option<Refusal> {
        if self.search.text.trim().is_empty() {
            return None;
        }
        match self.results(data) {
            Err(Nothing::CantBlock(name)) => Some(Refusal::CantBlock(name.into())),
            Err(Nothing::NotFound) => self.search.text.parse::<Site>().err(),
            _ => None,
        }
    }

    /// The items to add, or why there is none.
    fn results(&self, data: &Data) -> Result<Vec<Item>, Nothing> {
        let words = self.search.text.trim().to_lowercase();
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
        let (had, mut new): (Vec<_>, Vec<_>) = all.partition(|item| self.items.contains(item));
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

/// Those of `items` that the others have not.
fn only_in<'a>(items: &'a [Item], others: &[Item]) -> Vec<&'a Item> {
    let here = |item: &&Item| !others.contains(item);
    items.iter().filter(here).collect()
}

/// What Embargo is asked to put in a list.
pub(crate) fn choice<'a>(name: &str, items: impl IntoIterator<Item = &'a Item>) -> Choice {
    let (apps, sites) = apart(items);
    let name = name.into();
    Choice { name, apps, sites }
}

/// The bundle IDs of the apps, and the addresses of the sites.
fn apart<'a>(items: impl IntoIterator<Item = &'a Item>) -> (Vec<String>, Vec<String>) {
    let (mut apps, mut sites) = (Vec::new(), Vec::new());
    for item in items {
        match item {
            Item::App(id) => apps.push(id.clone()),
            Item::Site(address) => sites.push(address.clone()),
        }
    }
    (apps, sites)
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

/// Changes what the form holds.
fn edit(window: &mut Window, change: impl FnOnce(&mut ListForm)) {
    window.edited();
    if let Some(form) = form(window) {
        change(form);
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
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.name))
        .on_input_change(|window: &mut Window, _: &mut Tx| window.edited());
    let name = if form.is_new() {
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
        el().equal_columns(2).gap(8.0).children(items)
    };
    let items = parts::card(look).child(
        col()
            .key("items")
            .max_h(ITEMS_HEIGHT)
            .padding(8.0)
            .scroll(ScrollSpec::default())
            .child(items),
    );
    let body = col()
        .children(note)
        .child(name)
        .child(search(form, look))
        .child(items);

    let missing = form.request(data).err();
    let delete = (!form.is_new()).then(|| {
        let held = !holders.is_empty();
        let delete = parts::delete_button(look).on_press(Window::ask_to_delete);
        parts::off_when(held, delete)
    });
    let save = parts::button(look, Kind::Main, None, "Save")
        .key("save")
        .on_press(Window::save_list);
    let foot = Foot {
        delete,
        save: Some(parts::off_when(missing.is_some(), save)),
        line: missing,
    };
    let title = if form.is_new() {
        "New list"
    } else {
        "Edit list"
    };
    window::sheet(window, look, title, body, foot)
}

/// Cuts through a row, so that a person sees that there are more.
const ITEMS_HEIGHT: f32 = 8.0 + 5.0 * (44.0 + 8.0) + 24.0;

fn item_row(item: &Item, stays: bool, data: &Data, look: &Look) -> El {
    let name = data.name(item);
    let remove = (!stays).then(|| {
        let item = item.clone();
        parts::remove_button(look, &format!("Remove {name}"))
            .key("remove")
            .on_press(move |window: &mut Window| {
                edit(window, |form| form.items.retain(|kept| *kept != item));
            })
    });
    row()
        .key(format!("item-{name}"))
        .min_w(0.0)
        .min_h(44.0)
        .pl(5.0)
        .pr(9.0)
        .gap(8.0)
        .items_center()
        .radius(12.0)
        .fill(look.fill)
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
        .on_input_change(move |window: &mut Window, _: &mut Tx| {
            window.edited();
            open(window);
        })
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
        let picture = item_icon(&item, &data.apps, marks::SMALL);
        parts::result(look, picture, data.name(&item), kind, n == lit)
            .key(result_key(n))
            .on_press(move |window: &mut Window| {
                edit(window, |form| form.add(item.clone()));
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
        .children(data.looking.then(|| apps_are_coming(look)))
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

#[cfg(test)]
mod tests {
    use embargo_core::{App, Mac, State, Timestamp};

    use super::*;

    const NOW: Timestamp = Timestamp(1_805_673_600);

    /// A Mac with every app, in London.
    struct TestMac;

    impl Mac for TestMac {
        fn find_app(&self, text: &str) -> Option<App> {
            Some(App {
                id: text.into(),
                name: text.into(),
            })
        }

        fn offset_at(&self, _: Timestamp) -> i32 {
            0
        }
    }

    #[test]
    fn saves_only_what_the_person_changed() {
        // Given
        let change = |add: &str| Request::ChangeList {
            list: "Social".into(),
            name: None,
            add_apps: vec![],
            add_sites: vec![add.into()],
            remove_apps: vec![],
            remove_sites: vec![],
        };
        for command_is_first in [true, false] {
            let mut state = State::default();
            let social = Request::NewList {
                name: "Social".into(),
                apps: vec!["Slack".into()],
                sites: vec!["youtube.com".into()],
            };
            state.answer(social, NOW, &TestMac).unwrap();
            let mut data = Data::default();
            data.show(state.view(NOW, &TestMac));
            let mut form = ListForm::new(&data, data.lists[0].id);
            form.items.retain(|item| matches!(item, Item::App(_)));
            let mut requests = [change("x.com"), form.request(&data).unwrap()];
            if !command_is_first {
                requests.reverse();
            }
            // When
            for request in requests {
                state.answer(request, NOW, &TestMac).unwrap();
            }
            // Then
            data.show(state.view(NOW, &TestMac));
            let (apps, sites) = apart(&data.lists[0].items);
            assert_eq!((apps, sites), (vec!["Slack".into()], vec!["x.com".into()]));
        }
    }
}
