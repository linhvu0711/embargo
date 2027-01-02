//! The block screen: what stands in place of a blocked app.

use std::time::{Duration, Instant};

use embargo_core::{Access, Holding, Press, Target, View, Why};
use rune::{
    Align, Color, Cx, El, KeyPolicy, OverlayOptions, OverlayPlacement, OverlaySpec, Pixels,
    ScrollSpec, col, el, row, text,
};

use crate::acts::Acts;
use crate::look::{self, Look, Tone, font, title};
use crate::marks::{self, item_icon};
use crate::model::{BlockId, Data, Item, Step};
use crate::parts::{self, Kind, large_button, tall_button};
use crate::solo::Solo;
use crate::view::Rules;
use crate::{appearance, card, icons};

const WHITE: Color = Color::WHITE;
/// How wide the card is inside, for one block and for more.
const ONE: f32 = 364.0;
const MANY: f32 = 632.0;
const PADDING: f32 = 24.0;
/// Around what is inside a card that covers a window.
const COVER_PADDING: f32 = 20.0;
/// No card of one block is higher than this inside.
const TALLEST: f32 = 540.0;
/// What the panel keeps free of the rows of several blocks.
const AROUND_ROWS: f32 = 290.0;
const ROW_GAP: f32 = 10.0;
/// Room on each side of the card for the light that it casts.
const GLOW: f32 = 100.0;
/// A click sooner than this was not meant for the screen. macOS can also show
/// an app again just after it was hidden, which brings the screen back.
const SETTLE: Duration = Duration::from_millis(300);

/// What only the app around the screen can do. Each closes the screen.
pub enum Leave {
    Away,
    /// Opens the app with this bundle ID.
    Open(String),
}

/// The app that the screen is about.
pub struct Shown {
    pub app: String,
    /// Its bundle ID.
    pub id: String,
    pub why: Why,
    /// It would not hide, so the screen covers its window.
    pub covers: bool,
}

pub struct Screen {
    data: Data,
    pub shown: Shown,
    /// None when each running block holds the app.
    holding: Option<Holding>,
    /// Of the display or of the window.
    size: (f32, f32),
    came: Option<Instant>,
    go: fn(Leave),
    /// None for a screen that only draws.
    rules: Option<Box<dyn Rules>>,
}

impl Screen {
    /// Draws this data, and changes none of it.
    pub fn new(data: Data, shown: Shown) -> Self {
        Self {
            data,
            shown,
            holding: None,
            size: (920.0, 760.0),
            came: None,
            go: |_| (),
            rules: None,
        }
    }

    /// The screen of the app.
    pub fn of(rules: impl Rules + 'static, go: fn(Leave)) -> Self {
        let nothing = Shown {
            app: String::new(),
            id: String::new(),
            why: Why::App,
            covers: false,
        };
        Self {
            go,
            rules: Some(Box::new(rules)),
            ..Self::new(Data::default(), nothing)
        }
    }

    /// From now on it is about this app. `size` is that of the display or of the
    /// window.
    pub fn show(&mut self, shown: Shown, size: (f32, f32)) {
        self.data.found(vec![embargo_core::App {
            id: shown.id.clone(),
            name: shown.app.clone(),
        }]);
        self.shown = shown;
        self.data.refused = None;
        if let Some(view) = self.rules.as_ref().map(|rules| rules.view()) {
            self.learn(view);
        }
        self.size = size;
        self.came = Some(Instant::now());
    }

    /// How large the panel must be now.
    pub fn size(&self) -> (f32, f32) {
        let (width, height) = self.size;
        let solo = self.solo();
        let inside = if solo.many() { MANY } else { ONE };
        if self.shown.covers {
            // The card does not fit in a small window.
            let around = 2.0 * COVER_PADDING;
            return (width.max(inside + around), height.max(TALLEST + around));
        }
        let card = if solo.many() {
            AROUND_ROWS + card::rows_height(solo.blocks.len(), ROW_GAP)
        } else {
            TALLEST + 2.0 * PADDING
        };
        let light = 2.0 * GLOW;
        (
            width.min(inside + 2.0 * PADDING + light),
            height.min(card + light),
        )
    }

    /// The bundle ID of the app, when its icon is still to come.
    pub fn without_icon(&self) -> Option<String> {
        let id = &self.shown.id;
        self.data.icon(id).is_none().then(|| id.clone())
    }

    pub fn add_icons(&mut self, icons: Vec<(String, Option<Pixels>)>) {
        self.data.add_icons(icons);
    }

    /// What is true now. A break opens the app, so this has nothing to say.
    pub fn news(&mut self, view: View) {
        self.learn(view);
        if self.access() == Access::OnBreak {
            (self.go)(Leave::Away);
        }
    }

    /// Nothing holds the app back now. The screen stays only to say that the
    /// block is over.
    pub fn uncovered(&self) {
        if self.access() != Access::Over {
            (self.go)(Leave::Away);
        }
    }

    fn learn(&mut self, view: View) {
        let target = match self.shown.why {
            Why::App => Target::App(self.shown.id.clone()),
            Why::CantSay | Why::NotAllowed | Why::SwapFailed => Target::Browser,
        };
        self.holding = Some(view.holding(&target));
        self.data.show(view);
    }

    fn solo(&self) -> Solo<'_> {
        match &self.holding {
            Some(holding) => Solo::new(&self.data, holding, &self.shown.app),
            None => Solo::of_all(&self.data, &self.shown.app),
        }
    }

    fn access(&self) -> Access {
        self.solo().access
    }

    /// Nobody can put the screen away while the app is still behind it.
    fn stays(&self) -> bool {
        self.shown.covers && self.access() != Access::Over
    }

    /// A person wants to put it away.
    pub fn dismiss(&mut self) {
        let settled = self.came.is_none_or(|came| came.elapsed() > SETTLE);
        if settled && !self.stays() {
            (self.go)(Leave::Away);
        }
    }

    fn open_app(&mut self) {
        (self.go)(Leave::Open(self.shown.id.clone()));
    }
}

impl Acts for Screen {
    fn data(&self) -> &Data {
        &self.data
    }

    fn data_mut(&mut self) -> &mut Data {
        &mut self.data
    }

    fn rules(&self) -> Option<&dyn Rules> {
        self.rules.as_deref()
    }

    /// The pass is only on the screens of Embargo itself.
    fn ask_pass(&mut self, _: BlockId) {}

    fn pressed(&mut self, press: Press) {
        if let Some(view) = self.rules.as_ref().map(|rules| rules.view()) {
            self.learn(view);
        }
        match (self.access(), press) {
            (Access::OnBreak, _) => self.open_app(),
            (Access::Blocked, Press::KeepGoing) => self.dismiss(),
            _ => {}
        }
    }
}

pub fn spec() -> OverlaySpec<Screen> {
    OverlaySpec::new("screen", (0.0, 0.0), view)
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen),
            // For Esc and Tab.
            keys: KeyPolicy::OnDemand,
            ..OverlayOptions::default()
        })
        .interactive(true)
}

fn view(screen: &Screen, cx: &mut Cx<Screen>) -> El {
    let look = &appearance::look(screen.data.appearance, cx);
    let solo = screen.solo();
    let tone = solo
        .level()
        .map_or_else(Tone::on_break, |level| level.tone());
    let inside = if solo.many() { MANY } else { ONE };
    let content = col().w(inside).child(if solo.many() {
        many(screen, &solo, look)
    } else {
        one(screen, &solo, look)
    });
    if screen.shown.covers {
        let (app, over) = (&screen.shown.app, solo.access == Access::Over);
        let hides = format!(
            "{app} would not hide, so Embargo covers it. It is still open and you lose no work."
        );
        let hides = (!over).then(|| {
            line(&hides, 12.0, 17.0)
                .mt(18.0)
                .opacity(0.9)
                .align(Align::Center)
        });
        return card::ground(&tone, 20.0, screen.size().into())
            .w_full()
            .h_full()
            .center()
            .child(content.children(hides));
    }
    let asks = solo.blocks.iter();
    let asks = asks.filter(|block| !matches!(block.step, Step::Running));
    let back = (solo.access == Access::Blocked && asks.count() == 0).then(|| {
        large_button(look, Kind::White(tone), None, "Back to work")
            .key("away")
            .mt(14.0)
            .on_press(Screen::dismiss)
    });
    let width = inside + 2.0 * PADDING;
    let card = card::ground(
        &tone,
        30.0,
        [width, if solo.many() { 420.0 } else { 540.0 }],
    )
    .key("card")
    .w(width)
    .padding(PADDING)
    .box_shadow(look::edge(0.5, Color::BLACK.alpha(0.2)))
    .box_shadow(look::cast(24.0, 70.0, tone.ramp.1.alpha(0.6)))
    .child(content.children(back));
    el().w_full()
        .h_full()
        .center()
        .child(parts::growing(card, 0.95).modal(true, Screen::dismiss))
}

/// One block, or none any more: a large ring with the words under it.
fn one(screen: &Screen, solo: &Solo, look: &Look) -> El {
    let calm = !screen.shown.covers;
    let picture = picture(screen, marks::LARGEST);
    let words = |solo: &Solo| {
        col()
            .gap(10.0)
            .child(heading(&solo.title).align(Align::Center))
            .children(line_of(solo).map(|line| line.align(Align::Center)))
            .children(reason(&screen.shown).map(|reason| reason.align(Align::Center)))
    };
    let (ring, words) = match (solo.access, &solo.blocks[..]) {
        (Access::Blocked, [block, ..]) => {
            let (ring, controls) = card::alone::<Screen>(&screen.data, block, look, calm);
            let at = (0.15 - 0.5) * card::ALONE;
            let picture = el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(picture.rotate(-9_f32.to_radians()).offset(at, at));
            let level = row().center().child(card::chip(block.level));
            let words = col().gap(10.0).child(level).child(words(solo));
            let words = words.children(controls.map(|controls| controls.mt(12.0)));
            (ring.child(picture), words)
        }
        _ => {
            let words_of_button = format!("Go to {}", screen.shown.app);
            let white = Kind::White(Tone::easy());
            let go = tall_button(look, white, Some(&icons::GO), &words_of_button)
                .key("go")
                .on_press(Screen::open_app);
            (
                card::over(picture),
                words(solo).child(row().mt(12.0).child(go)),
            )
        }
    };
    col()
        .gap(18.0)
        .child(row().center().child(ring))
        .child(words)
}

/// A small card for each block.
fn many(screen: &Screen, solo: &Solo, look: &Look) -> El {
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(heading(&solo.title))
        .children(line_of(solo))
        .children(reason(&screen.shown));
    let top = row()
        .gap(16.0)
        .items_center()
        .child(picture(screen, marks::LARGER))
        .child(words);
    let cards = solo
        .blocks
        .iter()
        .map(|block| card::on_screen::<Screen>(&screen.data, block, look, MANY));
    let cards = el()
        .gap(ROW_GAP)
        .equal_rows(solo.blocks.len())
        .children(cards);
    let cards = col()
        .key("cards")
        .max_h(screen.size().1 - AROUND_ROWS)
        .clip_rounded(18.0)
        .scroll(ScrollSpec::default())
        .child(cards);
    col().gap(14.0).child(top).child(cards)
}

fn picture(screen: &Screen, size: marks::Size) -> El {
    let item = Item::App(screen.shown.id.clone());
    item_icon::<Screen>(&item, &screen.data, size.floating())
}

fn heading(words: &str) -> El {
    text(words)
        .role("heading")
        .font(title(26.0, 700.0, 31.0))
        .color(WHITE)
        .wrap()
        .text_wrap(rune::text::TextWrap::Balance)
}

fn line_of(solo: &Solo) -> Option<El> {
    solo.line.as_ref().map(|words| line(words, 15.0, 22.0))
}

fn line(words: &str, size: f32, height: f32) -> El {
    text(words)
        .font(font(size, 400.0, height))
        .color(WHITE)
        .opacity(0.92)
        .wrap()
}

/// Why all of a browser is blocked, and not only its pages.
fn reason(shown: &Shown) -> Option<El> {
    let app = &shown.app;
    let words = match shown.why {
        Why::App => return None,
        Why::CantSay => format!(
            "{app} can’t show Embargo which site is open, so all of it is blocked when a block \
             has sites."
        ),
        Why::NotAllowed => format!(
            "Embargo isn’t allowed to see the pages of {app}. Allow it in System Settings, \
             Privacy & Security, Automation."
        ),
        Why::SwapFailed => "Embargo couldn’t swap a blocked page.".into(),
    };
    Some(line(&words, 13.0, 19.0))
}
