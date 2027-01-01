//! Embargo's window: the side bar and the open page.

use rune::{AppSpec, Current, Cx, El, Icon, ScrollSpec, Tx, col, el, icon, row, text};

use crate::appearance::{Appearance, Saved};
use crate::look::{self, Look};
use crate::model::{Data, ListId};
use crate::{icons, lists, parts, settings};

/// Wix Madefor Display. Its licence goes into the app beside it.
static FONTS: &[&[u8]] = &[include_bytes!("../assets/WixMadeforDisplay.ttf")];

/// The top of the window moves it.
const DRAG_HEIGHT: f32 = 52.0;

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

#[derive(Default)]
pub struct Window {
    pub page: Page,
    pub data: Data,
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
        fonts: FONTS,
        families: ("Wix Madefor Display", "ui-monospace"),
        ..AppSpec::without_init("Embargo", (920.0, 760.0), view)
    }
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let look = &Look::new(window.appearance.is_dark(cx.system_dark()));
    cx.foreground(look.text);
    cx.focus_ring(3.0, 2.0, look.focus.alpha(0.6));
    parts::tips(look, cx);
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
            Page::Blocks => page("Blocks", None, el()),
            Page::Lists => lists::page(window, look),
            Page::Settings => settings::page(window, look),
        })
}

/// The title of a page, the button beside it, and what scrolls below.
pub(crate) fn page(name: &str, action: Option<El>, body: El) -> El {
    let head = row()
        .h(66.0)
        .pt(18.0)
        .pb(14.0)
        .px(24.0)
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
        .px(24.0)
        .pb(26.0)
        .scroll(ScrollSpec::default())
        .child(body);
    col().grow(1.0).min_w(0.0).child(head).child(body)
}

/// macOS draws the three window buttons in the space at the top.
fn side(window: &Window, look: &Look) -> El {
    col()
        .w(208.0)
        .pt(51.0)
        .px(12.0)
        .gap(3.0)
        .fill(look.side)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.edge)
        .children(Page::ALL.map(|page| nav(look, page, page == window.page)))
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
                .group_color(look.text),
        );
    if !open {
        return line.hover_fill(look.hover);
    }
    line.current(Current::Page)
        .fill(look.nav)
        .box_shadow(look::edge(0.5, look.edge))
        .box_shadow(look::cast(1.0, 3.0, look::shade(0.08)))
}
