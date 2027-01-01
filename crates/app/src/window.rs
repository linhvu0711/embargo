//! Embargo's window: the side bar and the open page.

use rune::{AppSpec, Current, Cx, El, Icon, ScrollSpec, Tx, WakeKey, col, el, icon, row, text};

use crate::appearance::{Appearance, Saved};
use crate::look::{self, Look};
use crate::model::{Act, BlockId, Data, Level, List, ListId, ScheduledId};
use crate::sample;
use crate::{blocks, icons, lists, parts, settings};

/// Wix Madefor Display. Its licence goes into the app beside it.
static FONTS: &[&[u8]] = &[include_bytes!("../assets/WixMadeforDisplay.ttf")];

/// The top of the window moves it.
const DRAG_HEIGHT: f32 = 52.0;
const SIDE_WIDTH: f32 = 208.0;
/// Beside what a page shows.
const MARGIN: f32 = 24.0;
/// The next second.
const SECOND: WakeKey = WakeKey::new(1);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Page {
    #[default]
    Blocks,
    Lists,
    Settings,
}

impl Page {
    const ALL: [Self; 3] = [Self::Blocks, Self::Lists, Self::Settings];

    fn name(self) -> &'static str {
        match self {
            Self::Blocks => "Blocks",
            Self::Lists => "Lists",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> &'static Icon {
        match self {
            Self::Blocks => &icons::BLOCKS,
            Self::Lists => &icons::LISTS,
            Self::Settings => &icons::SETTINGS,
        }
    }
}

/// What the start card on the Blocks page would start.
pub struct Quick {
    /// None for the first list.
    list: Option<ListId>,
    pub minutes: u16,
    pub level: Level,
}

impl Default for Quick {
    fn default() -> Self {
        Self {
            list: None,
            minutes: 60,
            level: Level::Easy,
        }
    }
}

#[derive(Default)]
pub struct Window {
    pub page: Page,
    pub data: Data,
    pub quick: Quick,
    /// The menu of the button that picks a list is open.
    pub list_menu: bool,
    pub(crate) appearance: Appearance,
    /// The list card under the pointer.
    pub(crate) pointed_list: Option<ListId>,
    saved: Option<Saved>,
}

impl Window {
    /// With `saved`, the appearance stays the same between two runs.
    pub fn new(data: Data, saved: Option<Saved>) -> Self {
        let appearance = saved.as_ref().map(Saved::read).unwrap_or_default();
        Self {
            data,
            appearance,
            saved,
            ..Self::default()
        }
    }

    pub(crate) fn act(&mut self, block: BlockId, act: Act) {
        sample::running::act(&mut self.data, block, act);
    }

    pub(crate) fn switch(&mut self, scheduled: ScheduledId) {
        sample::lists::switch(&mut self.data, scheduled);
    }

    pub(crate) fn quick_list(&self) -> Option<&List> {
        let chosen = self.quick.list.and_then(|id| self.data.list(id));
        chosen.or(self.data.lists.first())
    }

    pub(crate) fn pick_list(&mut self, list: ListId) {
        self.list_menu = false;
        self.quick.list = Some(list);
    }

    pub(crate) fn start_quick(&mut self) {
        let Quick { minutes, level, .. } = self.quick;
        if let Some(list) = self.quick_list().map(|list| list.id) {
            sample::running::start_block(&mut self.data, list, minutes, level);
        }
    }

    pub(crate) fn set_appearance(&mut self, choice: Appearance, tx: &mut Tx) {
        self.appearance = choice;
        tx.set_color_scheme(choice.scheme());
        if let Some(saved) = &self.saved
            && let Err(error) = saved.write(choice)
        {
            eprintln!("The appearance was not saved: {error}");
        }
    }
}

pub fn spec() -> AppSpec<Window> {
    AppSpec {
        min_size: Some((840.0, 560.0)),
        poll: Some(poll),
        fonts: FONTS,
        families: ("Wix Madefor Display", "ui-monospace"),
        ..AppSpec::without_init("Embargo", (920.0, 760.0), view)
    }
}

/// Draws each second, and only while someone can see it.
fn poll(window: &mut Window, _: f64, tx: &mut Tx) -> bool {
    if !tx.window_visible() {
        return false;
    }
    tx.wake_after_key(SECOND, sample::running::rest_of_second());
    sample::running::tick(&mut window.data)
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let look = &Look::new(window.appearance.is_dark(cx.system_dark()));
    cx.foreground(look.text);
    cx.focus_ring(3.0, 2.0, look.focus.alpha(0.6));
    parts::tips(look, cx);
    let width = cx.window_width() - SIDE_WIDTH - 2.0 * MARGIN;
    row()
        .w_full()
        .h_full()
        .fill(look.page)
        .child(
            el().key("drag")
                .absolute(0.0, 0.0)
                .w_full()
                .h(DRAG_HEIGHT)
                .window_drag(),
        )
        .child(side(window, look))
        .child(match window.page {
            Page::Blocks => blocks::page(window, look, width),
            Page::Lists => lists::page(window, look),
            Page::Settings => settings::page(window, look),
        })
        .children(window.list_menu.then(|| {
            let chosen = window.quick_list().map(|list| list.id);
            lists::menu(window, look, cx, blocks::LIST, chosen)
        }))
}

/// The title of a page, the button beside it, and what scrolls below.
pub(crate) fn page(name: &str, action: Option<El>, body: El) -> El {
    let head = row()
        .h(66.0)
        .pt(18.0)
        .pb(14.0)
        .px(MARGIN)
        .gap(8.0)
        .items_center()
        .child(
            text(name)
                .role("heading")
                .font(look::title(24.0, 700.0, 30.0))
                .grow(1.0),
        )
        .children(action);
    let body = col()
        .key(format!("{name}-page"))
        .grow(1.0)
        .min_h(0.0)
        .px(MARGIN)
        .pb(26.0)
        .scroll(ScrollSpec::default())
        .child(body);
    col().grow(1.0).min_w(0.0).child(head).child(body)
}

/// macOS draws the three window buttons in the space at the top.
fn side(window: &Window, look: &Look) -> El {
    col()
        .w(SIDE_WIDTH)
        .pt(51.0)
        .pl(12.0)
        // One more for the line.
        .pr(13.0)
        .gap(3.0)
        .fill(look.side)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.edge)
        .children(Page::ALL.map(|page| {
            let dot = window.data.running.first().filter(|_| page == Page::Blocks);
            nav(look, page, page == window.page)
                .children(dot.map(|block| el().size(8.0, 8.0).radius(4.0).fill(block.tone().mark)))
        }))
}

fn nav(look: &Look, page: Page, open: bool) -> El {
    let color = if open { look.text } else { look.text2 };
    let line = row()
        .key(page.name())
        .role("button")
        .hover_group()
        .h(40.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(12.0)
        .on_press(move |window: &mut Window| window.page = page)
        .child(icon(page.icon(), 19.0).color(color).group_color(look.text))
        .child(
            text(page.name())
                .font(look::font(14.0, if open { 600.0 } else { 500.0 }, 20.0))
                .color(color)
                .group_color(look.text)
                .grow(1.0),
        );
    if !open {
        return line.hover_fill(look.hover);
    }
    line.current(Current::Page)
        .fill(look.nav)
        .box_shadow(look::edge(0.5, look.edge))
        .box_shadow(look::cast(1.0, 3.0, look::shade(0.08)))
}
