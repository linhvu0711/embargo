//! The card of a block that runs: a large one, or a row when there are more.

use embargo_core::Press;
use rune::{Color, El, Tx, col, el, icon, row, text};

use crate::acts::Acts;
use crate::icons;
use crate::look::{self, Look, Tone, font, title};
use crate::marks::{self, item_icon};
use crate::model::{Act, Asked, Data, Level, Running, Step};
use crate::parts::{self, Kind};
use crate::ring::{lit, ring};
use crate::time::{a_wait, left};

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
}

const IN_ROW: Stand = Stand::Under {
    gap: 10.0,
    words: 30.0,
};

const SCENE: f32 = 236.0;
const CIRCLES: [(f32, f32); 2] = [(352.0, 0.14), (512.0, 0.09)];
/// Where the items stand, from the middle of the ring.
const PLACES: [(f32, f32, marks::Size); 8] = [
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
    let items = items.iter().zip(PLACES).map(|(item, (x, y, size))| {
        middle(item_icon(item, &data.apps, size.floating()).offset(x, y))
    });
    let scene = el()
        .h(SCENE)
        .mt(-12.0)
        .mb(10.0)
        .children(items)
        .child(middle(wall(data, block, size, 0.17)))
        .child(middle(timer));

    let circles = CIRCLES.map(|(side, alpha)| {
        let circle = el()
            .size(side, side)
            .radius(side / 2.0)
            .border(1.0, WHITE.alpha(alpha));
        // The middle of the scene, from the top of the card.
        let y = 16.0 + 26.0 - 12.0 + SCENE / 2.0;
        row()
            .pin(Some(0.0), Some(y - side / 2.0), Some(0.0), None)
            .center()
            .child(circle)
    });
    let strip = controls::<S>(data, block, look, Stand::Beside)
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
                .children(circles),
        )
        .child(col().padding(16.0).child(top).child(scene).child(strip))
}

/// One of two or three blocks that run at the same time.
pub fn small<S: Acts>(data: &Data, block: &Running, look: &Look, width: f32) -> El {
    let roomy = width >= ROOM_FOR_CHIP;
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
        .child(controls::<S>(data, block, look, IN_ROW).w(300.0));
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
        .child(wall(data, block, side, 0.15))
        .child(middle(icon(picture, side / SMALL_WALL * 26.0).color(WHITE)))
}

/// The colors behind a card.
fn ground(tone: &Tone, radius: f32, [width, height]: [f32; 2]) -> El {
    let light = [(0.0, tone.glow), (1.0, tone.glow.alpha(0.0))];
    col()
        .radius(radius)
        .linear_gradient(165_f32.to_radians(), tone.ramp.stops(0.92))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(radius)
                .radial_gradient([0.5, 0.42], [0.75 * width, 0.95 * height], light)
                .box_shadow(look::shine(WHITE.alpha(0.35))),
        )
}

fn words(words: &str) -> El {
    text(words).color(WHITE)
}

fn middle(child: El) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .child(child)
}

fn chip(level: Level) -> El {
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

/// The ring, with a dark disc this much smaller in it.
fn wall(data: &Data, block: &Running, side: f32, inset: f32) -> El {
    let lit = lit(block.span(), data.now);
    let open = block.on_break.is_some();
    let disc = side * (1.0 - 2.0 * inset);
    let shade = Color::BLACK;
    let edge = disc / 2.0 * 2_f32.sqrt();
    ring(&block.tone(), side, lit, open, WHITE, WHITE.alpha(0.239))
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

/// The words under the timer.
fn about_time(block: &Running) -> String {
    match (block.step, block.on_break) {
        (Step::Waiting(Asked::Stop, _), _) => "then you can stop".into(),
        (Step::Waiting(Asked::Break, _), _) => "then your break".into(),
        (Step::Ready(..), _) => "to choose".into(),
        (Step::Running, Some(_)) => "of your break left".into(),
        (Step::Running, None) => format!("until {}", block.end.clock()),
    }
}

/// What a person can do with the block.
fn controls<S: Acts>(data: &Data, block: &Running, look: &Look, stand: Stand) -> El {
    let main = Kind::White(block.tone());
    let button = |key, kind, picture, words: &str, act| {
        let id = block.id;
        let button = parts::button(look, kind, picture, words)
            .key(key)
            .on_press(move |screen: &mut S, _: &mut Tx| screen.act(id, act));
        match stand {
            Stand::Beside => button,
            Stand::Under { .. } => button.grow(1.0).px(8.0),
        }
    };
    let back = match block.on_break {
        Some(_) => "Back to my break",
        None => "Keep going",
    };
    let keep = button("keep", main, None, back, Act::Press(Press::KeepGoing));
    let stop = |act| button("stop", Kind::Clear, Some(&icons::STOP), "Stop block", act);
    let minutes = block.pick;
    let take = Act::Press(Press::Break(minutes));
    let (about, buttons) = match (block.step, block.on_break) {
        (Step::Waiting(asked, _), on_break) => {
            let then = match asked {
                Asked::Stop => "Then you can stop this block.".into(),
                Asked::Break => format!("Then you can take your {minutes} minute break."),
            };
            let goes_on =
                on_break.map(|span| format!("Your break goes on until {}.", span.until.clock()));
            (say(&then, goes_on), vec![keep])
        }
        (Step::Ready(asked, _), on_break) => {
            let goes_on = match on_break {
                Some(_) => "After that, your break goes on.",
                None => "After that, the block goes on.",
            };
            let (question, yes) = match asked {
                Asked::Stop => ("Still want to stop it?", stop(Act::Press(Press::Stop))),
                Asked::Break => (
                    "Still want a break?",
                    button(
                        "take",
                        Kind::Clear,
                        Some(&icons::CUP),
                        &format!("Take {minutes} minutes"),
                        take,
                    ),
                ),
            };
            let question = words(question).font(font(15.0, 600.0, 20.0));
            (lines(question, Some(goes_on.into())), vec![keep, yes])
        }
        (Step::Running, Some(span)) => {
            let cost = (block.level == Level::Hard)
                .then(|| format!("Stopping takes {}.", a_wait(block.wait)));
            let end = button(
                "end",
                main,
                Some(&icons::BACK),
                "End break",
                Act::Press(Press::EndBreak),
            );
            (
                say(&format!("Blocked again at {}", span.until.clock()), cost),
                vec![end, stop(Act::Press(Press::Stop))],
            )
        }
        (Step::Running, None) if block.level == Level::Locked => {
            let used = (!data.pass).then(|| {
                let next = data.next_pass.date();
                format!("Emergency pass used. Next one on {next}.")
            });
            (
                say(&format!("No breaks until {}.", block.end.clock()), used),
                vec![parts::off_when(!data.pass, stop(Act::AskPass))],
            )
        }
        (Step::Running, None) => {
            let button = button("ask", main, None, &format!("Take {minutes} min"), take);
            (
                break_length::<S>(block),
                vec![button.min_w(128.0), stop(Act::Press(Press::Stop))],
            )
        }
    };
    let refused = match &data.refused {
        Some((Some(id), words)) if *id == block.id => Some(small_line(words).role("alert")),
        _ => None,
    };
    let buttons = row().gap(8.0).children(buttons);
    let controls = match stand {
        Stand::Under { gap, words } => {
            let about = row().min_h(words).items_center().child(about.grow(1.0));
            col().gap(gap).child(about).child(buttons)
        }
        Stand::Beside => row()
            .gap(12.0)
            .items_center()
            .child(about.grow(1.0).min_w(0.0))
            .child(buttons),
    };
    col().gap(8.0).child(controls).children(refused)
}

fn say(about: &str, small: Option<String>) -> El {
    lines(words(about).font(font(13.0, 600.0, 20.0)), small)
}

fn lines(about: El, small: Option<String>) -> El {
    col()
        .child(about.wrap())
        .children(small.map(|small| small_line(&small)))
}

fn small_line(line: &str) -> El {
    words(line)
        .font(font(12.0, 500.0, 16.0))
        .opacity(0.9)
        .wrap()
}

fn break_length<S: Acts>(block: &Running) -> El {
    let id = block.id;
    let wait = (block.level == Level::Hard).then(|| {
        words(&format!("after {}", a_wait(block.wait)))
            .font(font(11.5, 500.0, 14.0))
            .opacity(0.9)
    });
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
