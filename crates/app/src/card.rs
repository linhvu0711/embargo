//! The card of a block that runs: a large one, or a row when there are more.

use embargo_core::Level;
use rune::{Align, Color, El, Tx, col, el, icon, row, text};

use crate::acts::Acts;
use crate::choices::{About, Choices, Pass, about_time, about_time_alone, choices};
use crate::icons;
use crate::look::{self, Look, Tone, font, title};
use crate::marks::{self, named_icon};
use crate::model::{Act, Data, Item, Looks, Running};
use crate::parts::{self, Kind};
use crate::ring::{lit, ring};
use crate::time::left;

const WHITE: Color = Color::WHITE;
/// The dark glass under the chip, the ring and the buttons.
const SHADE: f32 = 0.18;
/// From here on a timer has one more digit, and is smaller.
const LONG: i64 = 10 * 60 * 60;

/// How high a card usually is. Its light is an oval of its size, and no one
/// sees it when that is a little off.
const LARGE_HEIGHT: f32 = 346.0;
const SMALL_HEIGHT: f32 = 123.0;
/// A narrower row has no chip: the ring shows the level already, and the name
/// gets the room.
const ROOM_FOR_CHIP: f32 = 664.0;

/// How wide the ring of a small card is.
const SMALL_WALL: f32 = 88.0;
/// The part of the ring that is outside the dark disc in it, on each side.
pub const EDGE: f32 = 0.17;
const SMALL_EDGE: f32 = 0.15;

/// Where the buttons of a card stand.
#[derive(Clone, Copy)]
enum Stand {
    Beside,
    /// Under the words, and as wide as the card. The words get at least this
    /// height.
    Under {
        gap: f32,
        words: f32,
    },
    /// On the block screen, with large buttons. `calm` when that screen has a
    /// button that stands out more.
    Alone {
        calm: bool,
    },
}

const IN_ROW: Stand = Stand::Under {
    gap: 10.0,
    words: 30.0,
};

/// How wide the ring is on the block screen.
pub const ALONE: f32 = 196.0;

const SCENE: f32 = 236.0;
const ORBS: [f32; 2] = [352.0, 512.0];
/// Where an item stands, from the middle of the ring.
pub type Place = (f32, f32, marks::Size);

const PLACES: [Place; 8] = [
    (-163.0, -68.0, marks::LARGE),
    (163.0, -68.0, marks::LARGE),
    (-171.0, 43.0, marks::LARGE),
    (171.0, 43.0, marks::LARGE),
    (-255.0, -24.0, marks::LARGE),
    (255.0, -24.0, marks::LARGE),
    (-240.0, 84.0, marks::MIDDLE),
    (240.0, 84.0, marks::MIDDLE),
];

/// `width` is the card's.
pub fn large<S: Acts>(data: &Data, block: &Running, look: &Look, width: f32) -> El {
    let tone = block.tone();
    let list = data.list(block.list);
    let about = list.map_or(String::new(), |list| {
        if list.name == block.name {
            list.counts()
        } else {
            format!("{}, {}", list.name, list.counts())
        }
    });
    let top = row()
        .h(26.0)
        .gap(8.0)
        .items_center()
        .child(
            words(&block.name)
                .font(title(17.0, 700.0, 22.0))
                .shrink()
                .truncate(),
        )
        .child(
            words(&about)
                .font(font(12.5, 400.0, 20.0))
                .opacity(0.88)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(chip(block.level));

    let size = 232.0;
    let timer = col()
        .items_center()
        .gap(6.0)
        .child(timer(data, block, 35.0))
        .child(
            words(&about_time(block))
                .font(font(12.0, 500.0, 15.0))
                .opacity(0.92),
        );
    let items = list.map(|list| &list.items[..]).unwrap_or_default();
    let items = items.iter().map(|item| (item, data.name(item)));
    let scene = scene::<S>(SCENE, items, &PLACES, data)
        .mt(-12.0)
        .mb(10.0)
        .child(middle(wall(data, block, size, EDGE)))
        .child(middle(timer));

    // The middle of the scene, from the top of the card.
    let orbs = orbs(ORBS, 16.0 + 26.0 - 12.0 + SCENE / 2.0);
    let strip = controls::<S>(data, block, look, Stand::Beside, Pass::Here)
        .px(12.0)
        .py(10.0)
        .radius(16.0)
        .fill(Color::BLACK.alpha(SHADE));
    ground(&tone, 22.0, [width, LARGE_HEIGHT])
        .key(format!("block-{}", block.id.0))
        .box_shadow(look::cast(10.0, 30.0, tone.ramp.1.alpha(0.28)))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .clip_rounded(22.0)
                .children(orbs),
        )
        .child(col().padding(16.0).child(top).child(scene).child(strip))
}

/// The items around a ring, each with its name. The caller puts in the ring.
pub fn scene<'a, S: Acts>(
    height: f32,
    items: impl Iterator<Item = (&'a Item, &'a str)>,
    places: &[Place],
    data: &Data,
) -> El {
    let items = items.zip(places).map(|((item, name), &(x, y, size))| {
        middle(named_icon::<S>(item, name, data, size.floating()).offset(x, y))
    });
    el().h(height).children(items)
}

/// The two thin circles this wide around a ring, with their middle `y` below
/// the top of what they are put in.
pub fn orbs(sides: [f32; 2], y: f32) -> impl Iterator<Item = El> {
    sides
        .into_iter()
        .zip([0.14, 0.09])
        .map(move |(side, alpha)| {
            let orb = el()
                .size(side, side)
                .radius(side / 2.0)
                .border(1.0, WHITE.alpha(alpha));
            row()
                .pin(Some(0.0), Some(y - side / 2.0), Some(0.0), None)
                .center()
                .child(orb)
        })
}

/// The only block that holds what the block screen is about: its ring, and
/// what a person can do with it, when that is anything.
pub fn alone<S: Acts>(data: &Data, block: &Running, look: &Look, calm: bool) -> (El, Option<El>) {
    let timer = col()
        .items_center()
        .gap(6.0)
        .child(timer(data, block, 30.0))
        .children(
            about_time_alone(block)
                .map(|about| words(&about).font(font(12.0, 500.0, 15.0)).opacity(0.92)),
        );
    let ring = el()
        .size(ALONE, ALONE)
        .child(wall(data, block, ALONE, EDGE))
        .child(middle(timer));
    let stand = Stand::Alone { calm };
    let has_choices = choices(data, block, Pass::Elsewhere).about.is_some();
    let controls = || controls::<S>(data, block, look, stand, Pass::Elsewhere);
    (ring, has_choices.then(controls))
}

/// The ring of a block that is over, around this picture.
pub fn over(picture: El) -> El {
    el().size(ALONE, ALONE)
        .child(wall_of(&Tone::on_break(), ALONE, 0, true, EDGE))
        .child(middle(picture))
}

/// One of two or more blocks that run at the same time.
pub fn small<S: Acts>(data: &Data, block: &Running, look: &Look, width: f32) -> El {
    let roomy = width >= ROOM_FOR_CHIP;
    let controls = controls::<S>(data, block, look, IN_ROW, Pass::Here).w(300.0);
    row_of(data, block, roomy, controls, width)
}

/// The same on the block screen, which has no emergency pass.
pub fn on_screen<S: Acts>(data: &Data, block: &Running, look: &Look, width: f32) -> El {
    let controls = controls::<S>(data, block, look, IN_ROW, Pass::Elsewhere).w(270.0);
    row_of(data, block, true, controls, width)
}

/// How high this many rows usually are on the block screen.
pub fn rows_height(count: usize, gap: f32) -> f32 {
    let count = count as f32;
    count * SMALL_HEIGHT + (count - 1.0) * gap
}

fn row_of(data: &Data, block: &Running, roomy: bool, controls: El, width: f32) -> El {
    let name = name_line(block, roomy);
    let time = time_lines(data, block, if roomy { 34.0 } else { 31.0 }, 6.0);
    let content = row()
        .grow(1.0)
        .px(16.0)
        .py(14.0)
        .gap(18.0)
        .items_center()
        .child(small_wall(data, block, SMALL_WALL))
        .child(col().grow(1.0).min_w(0.0).gap(9.0).child(name).child(time))
        .child(controls);
    small_ground(block, [width, SMALL_HEIGHT]).child(content)
}

/// In the menu the parts of a card stand under each other. `tight` is for
/// more than one card.
pub fn in_menu<S: Acts>(data: &Data, block: &Running, look: &Look, width: f32, tight: bool) -> El {
    let (height, wall, digits) = if tight {
        (196.0, 0.68 * SMALL_WALL, 28.0)
    } else {
        (240.0, SMALL_WALL, 34.0)
    };
    let (above, below, line) = if tight {
        (6.0, 8.0, 4.0)
    } else {
        (12.0, 12.0, 6.0)
    };
    let time = row()
        .mt(above)
        .mb(below)
        .gap(14.0)
        .items_center()
        .child(small_wall(data, block, wall))
        .child(time_lines(data, block, digits, line));
    let content = col()
        .child(name_line(block, true))
        .child(time)
        .child(controls::<S>(
            data,
            block,
            look,
            Stand::Under {
                gap: if tight { 7.0 } else { 10.0 },
                words: 0.0,
            },
            Pass::Here,
        ));
    let content = if tight {
        content.pt(11.0).px(13.0).pb(12.0)
    } else {
        content.padding(14.0)
    };
    small_ground(block, [width, height]).child(content)
}

fn small_ground(block: &Running, size: [f32; 2]) -> El {
    let tone = block.tone();
    ground(&tone, 18.0, size)
        .key(format!("block-{}", block.id.0))
        .box_shadow(look::cast(6.0, 18.0, tone.ramp.1.alpha(0.25)))
}

fn name_line(block: &Running, with_chip: bool) -> El {
    row()
        .gap(8.0)
        .items_center()
        .child(
            words(&block.name)
                .font(title(14.0, 700.0, 20.0))
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(with_chip.then(|| chip(block.level)))
}

fn time_lines(data: &Data, block: &Running, size: f32, gap: f32) -> El {
    col().gap(gap).child(timer(data, block, size)).child(
        words(&about_time(block))
            .font(font(12.5, 400.0, 20.0))
            .opacity(0.92),
    )
}

/// The ring with the level in it, or a cup on a break.
fn small_wall(data: &Data, block: &Running, side: f32) -> El {
    let picture = match block.on_break {
        Some(_) => &icons::CUP,
        None => block.level.icon(),
    };
    el().size(side, side)
        .child(wall(data, block, side, SMALL_EDGE))
        .child(middle(icon(picture, side / SMALL_WALL * 26.0).color(WHITE)))
}

/// The colors behind a card, and the light along its top.
pub fn ground(tone: &Tone, radius: f32, size: [f32; 2]) -> El {
    backdrop(tone, radius, size).child(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(radius)
            .box_shadow(look::shine(WHITE.alpha(0.35))),
    )
}

/// The colors alone.
pub fn backdrop(tone: &Tone, radius: f32, [width, height]: [f32; 2]) -> El {
    let light = [(0.0, tone.glow), (1.0, tone.glow.alpha(0.0))];
    col()
        .radius(radius)
        .linear_gradient(165_f32.to_radians(), tone.ramp.stops(0.92))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(radius)
                .radial_gradient([0.5, 0.42], [0.75 * width, 0.95 * height], light),
        )
}

fn words(words: &str) -> El {
    text(words).color(WHITE)
}

pub fn middle(child: El) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .child(child)
}

pub fn chip(level: Level) -> El {
    row()
        .h(26.0)
        .pl(9.0)
        .pr(11.0)
        .gap(5.0)
        .items_center()
        .radius(13.0)
        .fill(Color::BLACK.alpha(SHADE))
        .child(icon(level.icon(), 14.0).color(WHITE))
        .child(words(level.name()).font(font(12.0, 600.0, 20.0)))
}

fn wall(data: &Data, block: &Running, side: f32, inset: f32) -> El {
    let lit = lit(block.span(), data.now);
    wall_of(&block.tone(), side, lit, block.on_break.is_some(), inset)
}

/// The ring, with a dark disc this much smaller in it.
pub fn wall_of(tone: &Tone, side: f32, lit: u8, open: bool, inset: f32) -> El {
    let disc = side * (1.0 - 2.0 * inset);
    let shade = Color::BLACK;
    let edge = disc / 2.0 * 2_f32.sqrt();
    ring(tone, side, lit, open, WHITE, WHITE.alpha(0.239))
        .center()
        .child(el().size(disc, disc).radius(disc / 2.0).radial_gradient(
            [0.5, 0.5],
            edge,
            [(0.55, shade.alpha(SHADE)), (1.0, shade.alpha(0.11))],
        ))
}

fn timer(data: &Data, block: &Running, size: f32) -> El {
    let seconds = block.span().until - data.now;
    let size = if seconds >= LONG { size * 0.86 } else { size };
    words(&left(seconds)).font(look::digits(size)).nowrap()
}

/// What a person can do with the block.
fn controls<S: Acts>(data: &Data, block: &Running, look: &Look, stand: Stand, pass: Pass) -> El {
    let Choices {
        about,
        small,
        buttons,
    } = choices(data, block, pass);
    let buttons = buttons.into_iter().map(|choice| {
        let (id, act) = (block.id, choice.act);
        let calm = matches!(stand, Stand::Alone { calm: true });
        let kind = if choice.main && !(choice.slider && calm) {
            Kind::White(block.tone())
        } else {
            Kind::Clear
        };
        let (picture, words) = (choice.picture, &choice.words);
        let button = match stand {
            Stand::Beside => parts::button(look, kind, picture, words),
            Stand::Under { .. } => parts::button(look, kind, picture, words).grow(1.0).px(8.0),
            Stand::Alone { .. } => parts::tall_button(look, kind, picture, words),
        };
        let button = button
            .key(choice.key)
            .on_press(move |screen: &mut S| screen.act(id, act));
        // Its words get longer with the slider, and the slider must not move.
        let button = if choice.slider {
            button.min_w(128.0)
        } else {
            button
        };
        parts::off_when(choice.off, button)
    });
    let align = match stand {
        Stand::Alone { .. } => Align::Center,
        _ => Align::Start,
    };
    let about = about.map(|about| match about {
        About::Say(about) => lines(words(&about).font(font(13.0, 600.0, 20.0)), small, align),
        About::Ask(about) => lines(words(about).font(font(15.0, 600.0, 20.0)), small, align),
        About::BreakLength => break_length::<S>(block, small),
    });
    let refused = match &data.refused {
        Some((Some(id), words)) if *id == block.id => {
            Some(small_line(words).align(align).role("alert"))
        }
        _ => None,
    };
    let has_buttons = buttons.len() > 0;
    let buttons = has_buttons.then(|| row().gap(8.0).children(buttons));
    let controls = match stand {
        Stand::Under { gap, words } => {
            let about = about.map(|about| {
                let about = about.grow(1.0);
                row().min_h(words).items_center().child(about)
            });
            col().gap(gap).children(about).children(buttons)
        }
        Stand::Alone { .. } => col().gap(12.0).children(about).children(buttons),
        Stand::Beside => row()
            .gap(12.0)
            .items_center()
            .children(about.map(|about| about.grow(1.0).min_w(0.0)))
            .children(buttons),
    };
    col().gap(8.0).child(controls).children(refused)
}

fn lines(about: El, small: Option<String>, align: Align) -> El {
    col()
        .child(about.wrap().align(align))
        .children(small.map(|small| small_line(&small).align(align)))
}

fn small_line(line: &str) -> El {
    words(line)
        .font(font(12.0, 500.0, 16.0))
        .opacity(0.9)
        .wrap()
}

fn break_length<S: Acts>(block: &Running, wait: Option<String>) -> El {
    let id = block.id;
    let wait = wait.map(|wait| words(&wait).font(font(11.5, 500.0, 14.0)).opacity(0.9));
    let slider = parts::slider(
        &block.tone(),
        block.pick,
        move |screen: &mut S, minutes, _: &mut Tx| screen.act(id, Act::Pick(minutes)),
    );
    row()
        .gap(12.0)
        .items_center()
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(icon(&icons::CUP, 16.0).color(WHITE))
                .child(
                    col()
                        .child(words("Take a break").font(font(13.0, 600.0, 16.0)))
                        .children(wait),
                ),
        )
        .child(slider.grow(1.0))
}
