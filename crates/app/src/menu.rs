//! The menu under the menu bar icon: the same blocks and the same form as in
//! the window.

use embargo_core::{BlockId, Level, ListId, View};
use rune::{
    ContentSizing, Cx, El, KeyEvent, KeyPolicy, OverlayInput, OverlayOptions, OverlaySpec,
    ScrollSpec, SystemMaterial, Tx, col, el, row, text,
};

use crate::acts::{self, Acts, Asks, Starts, Ticks};
use crate::blocks::form_in_place;
use crate::dialogs::pass_words;
use crate::look::{Look, font, title};
use crate::model::{Data, Looks};
use crate::parts::{self, Kind, button, menu_row};
use crate::time::short;
use crate::view::Rules;
use crate::window::{Line, Page, Quick};
use crate::{appearance, card, icons, lists};

const WIDTH: f32 = 338.0;
const PADDING: f32 = 9.0;
/// Between the menu bar and the menu.
const ABOVE: f32 = 5.0;
/// The shadow of the menu needs this much of the panel around it.
pub const MARGIN: f32 = 60.0;
/// The whole panel. Its height follows what is in it.
pub const PANEL_WIDTH: f32 = WIDTH + 2.0 * MARGIN;
const LIST: &str = "list";

/// What only the app around the menu can do. Each closes the menu.
pub enum Go {
    Away,
    Open(Page),
    NewList,
    Quit,
}

pub struct Menu {
    pub data: Data,
    pub quick: Quick,
    /// The person wants to start one more block.
    pub form: bool,
    /// Asks about the emergency pass, to end this block.
    pub pass: Option<BlockId>,
    list_menu: bool,
    /// Why the form could not start a block.
    refused: Option<String>,
    /// What the display has room for.
    height: f32,
    go: fn(Go),
    /// None for a menu that only draws.
    rules: Option<Box<dyn Rules>>,
}

impl Menu {
    /// Draws this data, and changes none of it.
    pub fn new(data: Data) -> Self {
        Self {
            data,
            quick: Quick::default(),
            form: false,
            pass: None,
            list_menu: false,
            refused: None,
            height: 770.0,
            go: |_| (),
            rules: None,
        }
    }

    /// The menu of the app.
    pub fn of(rules: impl Rules + 'static, go: fn(Go)) -> Self {
        Self {
            go,
            rules: Some(Box::new(rules)),
            ..Self::new(Data::default())
        }
    }

    /// Each time it opens it starts again. `display` is the height of the one
    /// it opens on.
    pub fn open(&mut self, display: f32) {
        self.form = false;
        self.pass = None;
        self.list_menu = false;
        self.refused = None;
        self.data.forget_refusals();
        self.height = display - 44.0;
        self.refresh();
    }

    fn dismiss(&mut self) {
        if self.list_menu {
            self.list_menu = false;
        } else {
            (self.go)(Go::Away);
        }
    }

    fn pick_list(&mut self, list: ListId) {
        self.list_menu = false;
        self.edit_quick(|quick| quick.list = Some(list));
    }

    /// None also when the block it asks about is over.
    fn pass_words(&self) -> Option<(String, String)> {
        pass_words(&self.data, self.pass?)
    }

    fn end_locked(&mut self) {
        if let Some(block) = self.pass.take() {
            self.use_pass(block);
        }
    }
}

impl Acts for Menu {
    fn data(&self) -> &Data {
        &self.data
    }

    fn data_mut(&mut self) -> &mut Data {
        &mut self.data
    }

    fn rules(&self) -> Option<&dyn Rules> {
        self.rules.as_deref()
    }

    fn ask_pass(&mut self, block: BlockId) {
        self.pass = Some(block);
    }

    fn ticks(&self) -> Ticks {
        // The question takes the place of the blocks.
        match self.pass_words() {
            Some(_) => Ticks::Never,
            None => Ticks::of_blocks(&self.data),
        }
    }
}

impl Asks for Menu {
    fn refused_mut(&mut self) -> &mut Option<String> {
        &mut self.refused
    }
}

impl Starts for Menu {
    fn quick_mut(&mut self) -> &mut Quick {
        &mut self.quick
    }

    fn start_quick(&mut self) {
        let Quick { minutes, level, .. } = self.quick;
        if let Some(list) = self.quick.list(&self.data)
            && self.start(list, minutes, level)
        {
            self.form = false;
        }
    }
}

/// What the menu bar shows beside its icon, and if the icon is the cup of a
/// break. The time is that of the block that ends last.
pub fn in_bar(view: &View) -> (bool, String) {
    let breaks = view.running.iter().filter_map(|block| block.break_until);
    if let Some(until) = breaks.map(|until| until.at.0).min() {
        return (true, short(until - view.now.at.0));
    }
    let ends = view.running.iter().map(|block| block.seconds_left).max();
    (false, ends.map(short).unwrap_or_default())
}

pub fn spec() -> OverlaySpec<Menu> {
    OverlaySpec::new("menu", (PANEL_WIDTH, 0.0), view)
        .options(OverlayOptions {
            keys: KeyPolicy::OnDemand,
            // A click on the shadow goes to what is under it.
            input: OverlayInput::Regions,
            ..OverlayOptions::default()
        })
        .sizing(ContentSizing::FitHeight)
        .on_key(on_key)
        .on_focus(|menu, focused, _| {
            if !focused {
                (menu.go)(Go::Away);
            }
        })
        .poll(|menu, _, tx| acts::each_second(menu, tx))
}

/// The keys that the menu names.
fn on_key(menu: &mut Menu, event: &KeyEvent, _: &mut Tx) -> bool {
    match event.key {
        rune::Key::Escape => menu.dismiss(),
        rune::Key::Command(',') => (menu.go)(Go::Open(Page::Settings)),
        rune::Key::Command('q') => (menu.go)(Go::Quit),
        _ => return false,
    }
    true
}

fn view(menu: &Menu, cx: &mut Cx<Menu>) -> El {
    let look = &appearance::look(menu.data.appearance, cx);
    let data = &menu.data;
    let line = || el().h(1.0).mx(8.0).my(7.0).fill(look.line);
    let top = match menu.pass_words() {
        Some(words) => pass(look, words),
        None => blocks(menu, look),
    };
    let next = data.next.filter(|_| menu.pass.is_none());
    let next = next.and_then(|(id, start)| {
        let (name, day) = (&data.scheduled(id)?.name, start.day_word(data.now));
        let words = format!("Next: {name}, {day} {}", start.clock());
        let words = text(words).font(font(13.0, 500.0, 20.0)).color(look.text2);
        let row = row().h(32.0).px(9.0).gap(9.0).items_center();
        let picture = rune::icon(&icons::CALENDAR, 16.0).color(look.text2);
        let row = row.child(picture).child(words.shrink().truncate());
        Some(col().child(line()).child(row))
    });
    let quit = match data.quit_after {
        Some(end) => {
            let end = format!("after {}", end.clock());
            menu_row(look, &icons::POWER, "Quit Embargo", &end)
                .disabled(true)
                .opacity(0.7)
        }
        None => menu_row(look, &icons::POWER, "Quit Embargo", "⌘Q"),
    };
    let menu_box = look
        .float(col())
        .hit()
        .w(WIDTH)
        .max_h(menu.height)
        .padding(PADDING)
        .radius(24.0)
        .fill(look.glass)
        .system_material(SystemMaterial::Glass)
        .child(top)
        .children(next)
        .child(line())
        .child(
            menu_row(look, &icons::WINDOW, "Open Embargo", "")
                .key("open")
                .on_press(|menu: &mut Menu| (menu.go)(Go::Open(Page::Blocks))),
        )
        .child(
            menu_row(look, &icons::SETTINGS, "Settings", "⌘,")
                .key("settings")
                .on_press(|menu: &mut Menu| (menu.go)(Go::Open(Page::Settings))),
        )
        .child(
            quit.key("quit")
                .on_press(|menu: &mut Menu| (menu.go)(Go::Quit)),
        );
    let menu_list = menu.list_menu.then(|| {
        let chosen = menu.quick.list(data);
        lists::menu(data, look, cx, LIST, chosen, Menu::pick_list, Menu::dismiss)
    });
    col()
        .w_full()
        .pt(ABOVE)
        .px(MARGIN)
        .pb(MARGIN)
        .child(menu_box)
        .children(menu_list)
}

/// The cards, and the form or the line that opens it.
fn blocks(menu: &Menu, look: &Look) -> El {
    let data = &menu.data;
    let running = &data.running;
    let tight = running.len() > 1;
    let cards = running
        .iter()
        .map(|block| card::in_menu::<Menu>(data, block, look, WIDTH - 2.0 * PADDING, tight));
    let cards = (!running.is_empty()).then(|| {
        col()
            .key("cards")
            .gap(8.0)
            .mb(4.0)
            .min_h(120.0)
            .shrink()
            .radius(18.0)
            .clip_rounded(18.0)
            .scroll(ScrollSpec::default())
            .children(cards)
    });
    let rest = if running.is_empty() || menu.form {
        form(menu, look)
    } else {
        menu_row(look, &icons::PLUS, "Start another block…", "")
            .key("another")
            .on_press(|menu: &mut Menu| menu.form = true)
    };
    col().min_h(0.0).shrink().children(cards).child(rest)
}

fn form(menu: &Menu, look: &Look) -> El {
    let data = &menu.data;
    let form = col().gap(11.0).pt(8.0).px(8.0).pb(10.0);
    let heading = |words: &str| text(words).role("heading").font(title(18.0, 700.0, 24.0));
    if data.lists.is_empty() {
        let words = text("Make a list first.")
            .font(font(13.0, 400.0, 20.0))
            .color(look.text2);
        let new = button(look, Kind::Main, Some(&icons::PLUS), "New list")
            .key("new-list")
            .on_press(|menu: &mut Menu| (menu.go)(Go::NewList));
        return form
            .child(heading("Nothing is blocked"))
            .child(words)
            .child(new);
    }
    let name = if data.running.is_empty() {
        "Start a block"
    } else {
        "Start another block"
    };
    let open: fn(&mut Menu) = |menu| menu.list_menu = true;
    let chosen = menu.quick.list(data);
    let select = lists::select(data, look, LIST, chosen, menu.list_menu, open);
    let refused = menu.refused.as_ref();
    let refused = refused.map(|words| Line::wrong(words).draw(look));
    form.child(heading(name)).child(form_in_place::<Menu>(
        &menu.quick,
        data,
        look,
        select,
        None,
        refused,
    ))
}

fn pass(look: &Look, (heading, words): (String, String)) -> El {
    let keep = button(look, Kind::Main, None, "Keep the block")
        .key("keep-block")
        .grow(1.0)
        .px(8.0)
        .on_press(|menu: &mut Menu| menu.pass = None);
    let go = button(look, Kind::Danger, None, "Use emergency pass")
        .key("use-pass")
        .grow(1.0)
        .px(8.0)
        .on_press(Menu::end_locked);
    col()
        .gap(11.0)
        .pt(8.0)
        .px(8.0)
        .pb(10.0)
        .items_start()
        .child(parts::tile(&icons::LOCKED, Level::Locked.tone().ramp))
        .child(
            text(heading)
                .role("heading")
                .font(title(18.0, 700.0, 24.0))
                .wrap(),
        )
        .child(
            text(words)
                .font(font(13.0, 400.0, 20.0))
                .color(look.text2)
                .wrap()
                .text_wrap(rune::text::TextWrap::Balance),
        )
        .child(row().w_full().gap(8.0).child(keep).child(go))
}
