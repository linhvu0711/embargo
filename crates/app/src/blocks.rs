//! The Blocks page, and the form that starts a block.

use embargo_core::{Length, Level, ListId};
use rune::{El, TextEdit, Tx, col, el, row, text};

use crate::acts::Acts;
use crate::look::{self, Look, Ramp, font, title};
use crate::model::{Data, Looks};
use crate::parts::{self, Kind};
use crate::ring::ring;
use crate::time::{Moment, length};
use crate::window::{self, Foot, Quick, Sheet, Window};
use crate::{card, icons, lists, schedule};

/// In minutes. The ring is full at the last one.
const LENGTHS: [u16; 4] = [25, 60, 120, 240];

const TITLE: &str = "Start a block";

pub struct StartForm {
    pub list: Option<ListId>,
    /// None for a length the person types.
    pub minutes: Option<u16>,
    pub hours: TextEdit,
    pub rest: TextEdit,
    pub level: Level,
}

impl StartForm {
    pub fn new(list: Option<ListId>) -> Self {
        Self {
            list,
            minutes: Some(60),
            hours: TextEdit::new("1"),
            rest: TextEdit::new("30"),
            level: Level::Easy,
        }
    }

    /// In minutes. None when it is too short or too long.
    fn length(&self) -> Option<u16> {
        let typed = || {
            let number = |field: &TextEdit| match field.text.as_str() {
                "" => Some(0),
                digits => digits.parse::<u16>().ok(),
            };
            let hours = number(&self.hours)?.checked_mul(60)?;
            hours.checked_add(number(&self.rest)?)
        };
        let minutes = self.minutes.or_else(typed)?;
        Length::of_minutes(minutes).map(|_| minutes)
    }
}

/// The open start form.
fn form(window: &mut Window) -> Option<&mut StartForm> {
    match window.sheets.last_mut() {
        Some(Sheet::Start(form)) => Some(form),
        _ => None,
    }
}

/// `width` is the page's.
pub fn page(window: &Window, look: &Look, width: f32) -> El {
    let data = &window.data;
    let new = || {
        parts::button(look, Kind::Main, Some(&icons::PLAY), TITLE)
            .key("start-a-block")
            .on_press(Window::open_start)
    };
    let top = match &data.running[..] {
        [] if data.lists.is_empty() => no_lists(look).key("no-lists"),
        [] => start_card(window, look).key("start-card"),
        [block] => card::large::<Window>(data, block, look, width),
        blocks => el().gap(10.0).equal_rows(blocks.len()).children(
            blocks
                .iter()
                .map(|block| card::small::<Window>(data, block, look, width)),
        ),
    };
    let body = col()
        .child(top)
        .child(schedule::section(window, look, width).key("scheduled"));
    window::page(
        window,
        look,
        "Blocks",
        (!data.running.is_empty()).then(new),
        body,
    )
}

fn no_lists(look: &Look) -> El {
    let words = "Make a list of what pulls you away. Then start a block.";
    let new = parts::button(look, Kind::Main, Some(&icons::PLUS), "New list")
        .key("new-list")
        .on_press(|window: &mut Window| window.open_list(None));
    let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
    parts::empty(look, tile, "Nothing is blocked", words, new)
}

/// A screen with a form that starts a block in place.
pub(crate) trait Starts: Acts {
    fn quick_mut(&mut self) -> &mut Quick;
    /// Starts what the form says.
    fn start_quick(&mut self);
}

fn quick_end(quick: &Quick, data: &Data) -> Moment {
    data.now + i64::from(quick.minutes) * 60
}

/// The list, the length and the level, and the button that starts the block.
/// `other` is for a length that is not here, and `refused` stands above the
/// button.
pub(crate) fn form_in_place<S: Starts>(
    quick: &Quick,
    data: &Data,
    look: &Look,
    select: El,
    other: Option<El>,
    refused: Option<El>,
) -> El {
    let (minutes, level) = (quick.minutes, quick.level);
    let lengths = LENGTHS.map(|choice| {
        parts::segment(look, &length(choice), choice == minutes)
            .key(format!("length-{choice}"))
            .on_press(move |screen: &mut S| screen.quick_mut().minutes = choice)
    });
    let levels = Level::ALL.map(|choice| {
        parts::level_segment(look, choice, choice == level)
            .key(choice.name())
            .on_press(move |screen: &mut S| screen.quick_mut().level = choice)
    });
    let end = quick_end(quick, data).clock();
    let (picture, start) = match level {
        Level::Locked => (&icons::LOCKED, format!("Lock until {end}")),
        _ => (&icons::PLAY, format!("Start, until {end}")),
    };
    let start = parts::large_button(look, Kind::Level(level.tone()), Some(picture), &start)
        .key("start")
        .on_press(S::start_quick);
    col()
        .gap(11.0)
        .child(select)
        .child(
            parts::segmented(look, "Length")
                .children(lengths)
                .children(other),
        )
        .child(parts::segmented(look, "Level").children(levels))
        .child(
            text(level.words())
                .font(font(12.0, 400.0, 16.0))
                .color(look.text2)
                .wrap()
                .min_h(32.0)
                .mt(-3.0)
                .mx(2.0),
        )
        .children(refused)
        .child(start)
}

/// Starts a block in place.
fn start_card(window: &Window, look: &Look) -> El {
    let (minutes, level) = (window.quick.minutes, window.quick.level);
    let tone = level.tone();
    let small = |words: &str| text(words).color(look.text2);

    let data = &window.data;
    let next = data
        .next
        .and_then(|(id, start)| Some((start, &data.scheduled(id)?.name)));
    let about = match next {
        Some((start, name)) => {
            let day = start.day_word(window.data.now);
            format!("{name} starts {day} at {}.", start.clock())
        }
        None => "Start a block when you want to focus.".into(),
    };
    let heading = col()
        .gap(2.0)
        .mb(2.0)
        .child(
            text("Nothing is blocked")
                .role("heading")
                .font(title(18.0, 700.0, 24.0)),
        )
        .child(small(&about).font(font(13.0, 400.0, 20.0)).wrap());
    let select = Window::list_select(
        window,
        look,
        lists::IN_PLACE,
        window.quick.list(&window.data),
    );
    let other = parts::segment(look, "Other", false)
        .key("length-other")
        .role("button")
        .on_press(Window::open_own_length);
    let end = quick_end(&window.quick, data).clock();
    let form = form_in_place::<Window>(&window.quick, data, look, select, Some(other), None);
    let form = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(11.0)
        .child(heading)
        .child(form);

    let full = f32::from(LENGTHS[LENGTHS.len() - 1]);
    let lit = (f32::from(minutes) / full * 48.0).round().max(4.0) as u8;
    let wall = ring(&tone, 216.0, lit, false, tone.mark, look.fill_hover)
        .center()
        .child(
            col()
                .items_center()
                .gap(6.0)
                .child(text(length(minutes)).font(look::digits(34.0)).nowrap())
                .child(small(&format!("until {end}")).font(font(12.0, 500.0, 15.0))),
        );
    parts::card(look).child(
        row()
            .py(22.0)
            .pr(22.0)
            .pl(26.0)
            .gap(26.0)
            .items_center()
            .child(wall)
            .child(form),
    )
}

pub(crate) fn sheet(window: &Window, form: &StartForm, look: &Look) -> El {
    let data = &window.data;
    if data.lists.is_empty() {
        let heading = text("Make a list first").font(font(13.0, 500.0, 20.0));
        let words = "A block needs to know what to block.";
        let tile = parts::large_tile(&icons::LISTS, Ramp::brand());
        let new = lists::new_button(look, Kind::Main);
        let missing = parts::missing(look, tile, heading, words, new);
        return window::sheet(window, look, TITLE, col().child(missing), Foot::default());
    }
    let length = form.length();
    let end = length.map(|minutes| data.now + i64::from(minutes) * 60);
    let locked = form.level == Level::Locked;
    let (picture, words) = match end {
        Some(end) if locked => (&icons::LOCKED, format!("Lock until {}", end.clock())),
        _ if locked => (&icons::LOCKED, "Start block".into()),
        _ => (&icons::PLAY, "Start block".into()),
    };
    let ready = form.list.zip(length);
    let level = form.level;
    let start = parts::button(look, Kind::Level(level.tone()), Some(picture), &words)
        .key("start-block")
        .on_press(move |window: &mut Window| {
            if let Some((list, minutes)) = ready {
                window.start_block(list, minutes, level);
            }
        });
    let foot = Foot {
        delete: None,
        line: None,
        save: Some(parts::off_when(ready.is_none(), start)),
    };
    let until = end.map(|end| {
        let tomorrow = if end.day() == data.now.day() {
            ""
        } else {
            " tomorrow"
        };
        format!("Ends at {}{tomorrow}", end.clock())
    });
    let lengths = LENGTHS.map(|choice| {
        parts::segment(look, &self::length(choice), form.minutes == Some(choice))
            .key(format!("length-{choice}"))
            .on_press(move |window: &mut Window| {
                if let Some(form) = self::form(window) {
                    form.minutes = Some(choice);
                }
            })
    });
    let other = parts::segment(look, "Other", form.minutes.is_none())
        .key("length-other")
        .on_press(|window: &mut Window, tx: &mut Tx| {
            if let Some(form) = self::form(window) {
                form.minutes = None;
            }
            tx.focus_when_shown("hours", false);
        });
    let lengths = parts::segmented(look, "Length")
        .children(lengths)
        .child(other);
    let list = Window::list_select(window, look, lists::IN_SHEET, form.list);
    let about = until.unwrap_or_default();
    let card = parts::card(look)
        .child(parts::form_row(look, &icons::LISTS, "List", "", [list]))
        .child(parts::form_line(look))
        .child(parts::form_row(
            look,
            &icons::CLOCK,
            "For",
            &about,
            [lengths],
        ))
        .children(
            form.minutes
                .is_none()
                .then(|| own_length(form, length.is_none(), look)),
        );
    let levels = parts::levels(look, level, Level::Easy, |window: &mut Window, level| {
        if let Some(form) = self::form(window) {
            form.level = level;
        }
    });
    window::sheet(window, look, TITLE, col().child(card).child(levels), foot)
}

/// The fields for a length the person types.
fn own_length(form: &StartForm, wrong: bool, look: &Look) -> El {
    let unit = |words: &str| text(words).font(font(13.0, 400.0, 20.0)).color(look.text2);
    let hours = parts::short_field(look, &form.hours, "Hours")
        .key("hours")
        .autofocus()
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.hours))
        .on_input_change(|window: &mut Window, _: &mut Tx| {
            if let Some(form) = self::form(window) {
                keep_digits(&mut form.hours);
            }
        });
    let minutes = parts::short_field(look, &form.rest, "Minutes")
        .key("minutes")
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.rest))
        .on_input_change(|window: &mut Window, _: &mut Tx| {
            if let Some(form) = self::form(window) {
                keep_digits(&mut form.rest);
            }
        });
    let words = wrong.then(|| {
        text("From 5 minutes to 24 hours.")
            .role("alert")
            .font(font(12.0, 500.0, 16.0))
            .color(look.red)
            .grow(1.0)
    });
    row()
        .mt(2.0)
        .px(14.0)
        .pb(9.0)
        .gap(8.0)
        .items_center()
        .justify_end()
        .children(words)
        .child(parts::red_when(wrong, look, hours))
        .child(unit("h"))
        .child(parts::red_when(wrong, look, minutes))
        .child(unit("min"))
}

fn keep_digits(typed: &mut TextEdit) {
    if typed.text.bytes().any(|typed| !typed.is_ascii_digit()) {
        let digits: String = typed.text.chars().filter(char::is_ascii_digit).collect();
        typed.replace_text(digits);
    }
}
