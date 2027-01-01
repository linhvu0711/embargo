//! The scheduled blocks on the Blocks page: today as a strip, and each block
//! as a row. And the form for one of them.

use rune::{Color, El, TextEdit, col, el, icon, row, text};

use crate::icons;
use crate::look::{self, Look, Ramp, Tone, font, title};
use crate::model::{Data, Level, ListId, Running, Scheduled, ScheduledId, Span};
use crate::parts::{self, Kind};
use crate::time::{Moment, TimeOfDay, WEEKDAYS, days_word};
use crate::window::{self, Foot, Sheet, Window};
use crate::{lists, marks};

const DAY: f32 = (24 * 60 * 60) as f32;
/// Between two lanes of the strip.
const LANE_GAP: f32 = 3.0;

/// `width` is the page's.
pub fn section(window: &Window, look: &Look, width: f32) -> El {
    let data = &window.data;
    let heading = text("Scheduled")
        .role("heading")
        .font(title(15.0, 600.0, 20.0))
        .grow(1.0);
    let heading = row()
        .mt(24.0)
        .mb(10.0)
        .ml(2.0)
        .items_center()
        .child(heading);
    if data.scheduled.is_empty() {
        let words = "Pick the days and times, and Embargo starts the block for you.";
        let new = parts::button(look, Kind::Main, Some(&icons::CALENDAR), "Schedule one")
            .key("new-block")
            .on_press(|window: &mut Window| window.open_block(ScheduledId::NEW));
        let tile = parts::large_tile(&icons::CALENDAR, Ramp::blue());
        return col().child(heading).child(parts::empty(
            look,
            tile,
            "No scheduled blocks",
            words,
            new,
        ));
    }
    let new = parts::icon_button(look, Kind::Plain, &icons::PLUS, "Schedule a block")
        .key("new-block")
        .on_press(|window: &mut Window| window.open_block(ScheduledId::NEW))
        .h(30.0)
        .my(-5.0);

    let run = |block: &Scheduled| {
        let id = Some(block.id);
        data.running.iter().find(|run| run.scheduled == id)
    };
    let mut rows: Vec<_> = data
        .scheduled
        .iter()
        .map(|block| (block, run(block), block.next_start(data.now)))
        .collect();
    rows.sort_by_key(|(block, run, next)| {
        let next = next.map_or(i64::MAX, |next| next.0);
        (run.is_none(), !block.on, next)
    });
    // The first one that waits for its time.
    let soon = rows
        .iter()
        .find(|(block, run, _)| run.is_none() && block.on)
        .map(|(block, ..)| block.id);
    let rows = rows.iter().enumerate().map(|(n, (block, run, next))| {
        let next = next.filter(|_| soon == Some(block.id));
        let line = el()
            .pin(
                Some(if n == 0 { 16.0 } else { 65.0 }),
                Some(0.0),
                Some(16.0),
                None,
            )
            .h(1.0)
            .fill(look.line);
        line_of(block, *run, next, data, look).child(line)
    });
    col().child(heading.child(new)).child(
        parts::card(look)
            .child(today(data, look, width - 32.0))
            .children(rows),
    )
}

fn line_of(
    block: &Scheduled,
    run: Option<&Running>,
    next: Option<Moment>,
    data: &Data,
    look: &Look,
) -> El {
    let id = block.id;
    let list = data.list(block.list);
    let about = format!(
        "{}, {} to {}. {}",
        days_word(block.days),
        block.start,
        block.end,
        list.map_or("", |list| &list.name)
    );
    let tag = match (run, next) {
        (Some(run), _) => {
            let words = match run.on_break {
                Some(_) => "On a break",
                None => "Running",
            };
            Some(parts::running_tag(&run.tone(), words))
        }
        (None, Some(next)) => {
            let day = next.day_word(data.now);
            Some(parts::tag(look, &format!("Next, {day} {}", next.clock())))
        }
        (None, None) => None,
    };
    let dim = if block.on { 1.0 } else { 0.5 };
    let tile = parts::tile(block.level.icon(), block.level.tone().ramp);
    let tile = if block.on { tile } else { tile.grayscale(1.0) };
    let letters = marks::SMALL.with_letters(look.text2);
    let pictures = list.map(|list| lists::pictures(list, data, 4, letters));
    let button = row()
        .key("edit")
        .role("button")
        .label(format!("{}, {about}", block.name))
        .grow(1.0)
        .min_w(0.0)
        .min_h(62.0)
        .py(10.0)
        .pl(16.0)
        .pr(10.0)
        .gap(13.0)
        .items_center()
        .radius(16.0)
        .hover_fill(look.hover)
        .on_press(move |window: &mut Window| window.open_block(id))
        .child(tile.opacity(dim))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .opacity(dim)
                .child(
                    text(block.name.as_str())
                        .font(font(14.0, 600.0, 20.0).tracking(-0.07))
                        .truncate(),
                )
                .child(
                    text(about)
                        .font(font(12.0, 400.0, 17.0))
                        .color(look.text2)
                        .truncate(),
                ),
        )
        .children(tag.map(|tag| tag.opacity(dim)))
        .children(pictures.map(|pictures| pictures.opacity(dim)));

    let name = format!("{}, on or off", block.name);
    let switch = parts::switch(look, &name, block.on)
        .key("switch")
        .on_press(move |window: &mut Window| window.switch(id));
    let switch = match data.holder(id) {
        Some(run) => {
            let (level, end) = (run.level.name(), run.end.clock());
            let why = format!("{level} is running. You can turn this off after {end}.");
            el().child(switch.disabled(true).opacity(0.45)).help(why)
        }
        None => switch,
    };
    row()
        .key(format!("scheduled-{}", id.0))
        .pr(16.0)
        .gap(4.0)
        .items_center()
        .child(button)
        .child(switch)
}

/// A block in the strip.
struct Bar<'a> {
    /// Parts of the day.
    left: f32,
    width: f32,
    level: Level,
    name: &'a str,
    past: bool,
}

/// The day from midnight to midnight. Blocks at the same time are in lanes
/// under each other.
fn today(data: &Data, look: &Look, width: f32) -> El {
    let midnight = Moment::new(data.now.day(), TimeOfDay(0));
    let part = |moment: Moment| (moment - midnight) as f32 / DAY;
    let bar = |span: Span, level, name| {
        let (left, right) = (part(span.from).max(0.0), part(span.until).min(1.0));
        (right > left).then_some(Bar {
            left,
            width: right - left,
            level,
            name,
            past: span.until <= data.now,
        })
    };
    let scheduled = data.scheduled.iter().filter(|block| block.on);
    let scheduled = scheduled.flat_map(|block| {
        // One that started yesterday can still run today.
        [data.now.day() - 1, data.now.day()]
            .into_iter()
            .filter_map(|day| block.run(day))
            .filter_map(move |span| bar(span, block.level, &block.name))
    });
    let others = data.running.iter().filter(|run| run.scheduled.is_none());
    let others = others.filter_map(|run| {
        let span = Span {
            from: run.start,
            until: run.end,
        };
        bar(span, run.level, &run.name)
    });
    let mut bars: Vec<_> = scheduled.chain(others).collect();
    bars.sort_by(|a, b| a.left.total_cmp(&b.left));

    // Where each lane ends so far.
    let mut lanes: Vec<f32> = Vec::new();
    let bars: Vec<_> = bars
        .into_iter()
        .map(|bar| {
            let end = bar.left + bar.width;
            let free = lanes.iter().position(|end| *end <= bar.left + 0.0001);
            let lane = free.unwrap_or(lanes.len());
            if free.is_some() {
                lanes[lane] = end;
            } else {
                lanes.push(end);
            }
            (bar, lane as f32)
        })
        .collect();
    let count = lanes.len().max(1) as f32;
    let height = if count > 1.0 { 26.0 } else { 38.0 };
    let bars = bars.into_iter().map(|(bar, lane)| {
        draw(&bar, look, width)
            .left_frac(bar.left)
            .w_frac(bar.width)
            .mt(lane * (height + LANE_GAP))
            .h(height)
    });
    let strip = el()
        .h(count * height + (count - 1.0) * LANE_GAP)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(look.fill)
        .children(bars);
    let now = el()
        .pin(None, Some(-5.0), None, Some(-3.0))
        .left_frac(part(data.now))
        .w(2.0)
        .ml(-1.0)
        .radius(1.0)
        .fill(look.text)
        .child(
            el().absolute(-3.0, -3.0)
                .size(8.0, 8.0)
                .radius(4.0)
                .fill(look.text)
                .box_shadow(look::edge(2.0, look.card)),
        );
    let hours = ["00", "06", "12", "18", "24"].map(|hour| {
        text(hour)
            .font(font(11.0, 400.0, 14.0).features("tnum"))
            .color(look.text2)
    });
    col()
        .label("Today")
        .pt(14.0)
        .px(16.0)
        .pb(10.0)
        .gap(7.0)
        .child(col().child(strip).child(now))
        .child(row().justify_between().children(hours))
}

/// `width` is the strip's. The name shows only when all of it fits.
fn draw(bar: &Bar, look: &Look, width: f32) -> El {
    let color = if bar.past { look.text2 } else { Color::WHITE };
    let fits = bar.name.chars().count() as f32 * 6.6 + 42.0 < bar.width * width;
    let name = fits.then(|| {
        text(bar.name)
            .font(font(11.5, 600.0, 20.0))
            .color(color)
            .nowrap()
    });
    let block = row()
        .pin(None, Some(0.0), None, None)
        .px(9.0)
        .gap(5.0)
        .items_center()
        .radius(9.0)
        .clip_rounded(9.0)
        .child(icon(bar.level.icon(), 13.0).color(color))
        .children(name);
    if bar.past {
        return block.fill(look.fill_hover);
    }
    let Tone { ramp, strip, .. } = bar.level.tone();
    block
        .linear_gradient(165_f32.to_radians(), Ramp(ramp.0, strip).stops(1.0))
        .box_shadow(look::shine(Color::WHITE.alpha(0.33)))
}

pub struct BlockForm {
    pub(crate) id: ScheduledId,
    pub name: TextEdit,
    pub list: Option<ListId>,
    days: [bool; 7],
    start: TextEdit,
    end: TextEdit,
    level: Level,
}

impl BlockForm {
    pub fn new(data: &Data, id: ScheduledId) -> Self {
        match data.scheduled(id) {
            Some(block) => Self {
                id,
                name: TextEdit::new(block.name.as_str()),
                list: Some(block.list),
                days: block.days,
                start: TextEdit::new(block.start.to_string()),
                end: TextEdit::new(block.end.to_string()),
                level: block.level,
            },
            None => Self {
                id,
                name: TextEdit::new(""),
                list: data.lists.first().map(|list| list.id),
                days: [true, true, true, true, true, false, false],
                start: TextEdit::new("09:00"),
                end: TextEdit::new("12:00"),
                level: Level::Hard,
            },
        }
    }

    pub fn changed(&self, data: &Data) -> bool {
        let typed = |form: &Self| [&form.name, &form.start, &form.end].map(|f| f.text.clone());
        let old = Self::new(data, self.id);
        typed(self) != typed(&old)
            || (self.list, self.days, self.level) != (old.list, old.days, old.level)
    }

    fn times(&self) -> (Option<TimeOfDay>, Option<TimeOfDay>) {
        let read = |field: &TextEdit| TimeOfDay::read(&field.text);
        (read(&self.start), read(&self.end))
    }

    /// The block, or what is still missing. #7 says what is wrong with the
    /// times.
    pub(crate) fn block(&self, data: &Data) -> Result<Scheduled, &'static str> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err("Give it a name.");
        }
        let list = self.list.ok_or("Pick a list.")?;
        if self.days == [false; 7] {
            return Err("Pick at least one day.");
        }
        let (Some(start), Some(end)) = self.times() else {
            return Err("");
        };
        if start == end {
            return Err("");
        }
        let block = Scheduled {
            id: self.id,
            name: name.into(),
            list,
            days: self.days,
            start,
            end,
            level: self.level,
            on: data.scheduled(self.id).is_none_or(|block| block.on),
        };
        // While it runs on Hard or Locked, its end can only move later.
        let sooner = |run: &Running| block.span(run.start.day()).until < run.end;
        if data.holder(self.id).is_some_and(sooner) {
            return Err("");
        }
        Ok(block)
    }
}

/// The open form for a scheduled block.
fn form(window: &mut Window) -> Option<&mut BlockForm> {
    match window.sheets.last_mut() {
        Some(Sheet::Block(form)) => Some(form.as_mut()),
        _ => None,
    }
}

pub(crate) fn sheet(window: &Window, form: &BlockForm, look: &Look) -> El {
    let data = &window.data;
    let old = data.scheduled(form.id);
    let holder = data.holder(form.id);
    let held = holder.is_some();
    let note = holder.map(|run| {
        let (level, end) = (run.level.name(), run.end.clock());
        let words = format!(
            "This block is running on {level}. Until {end} you can make it stricter, not looser."
        );
        parts::note(look, run.level.icon(), &words).key("note")
    });

    let name = parts::field(look, &form.name, "Name", "Morning work")
        .key("name")
        .w(270.0)
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.name));
    let name = if old.is_none() {
        name.autofocus()
    } else {
        name
    };
    let list = if data.lists.is_empty() {
        lists::new_button(look, Kind::Plain)
    } else {
        let select = lists::select(window, look, lists::IN_SHEET, form.list);
        parts::off_when(held, select)
    };
    let what = parts::card(look)
        .child(parts::form_row(look, &icons::PEN, "Name", "", [name]))
        .child(parts::form_line(look))
        .child(parts::form_row(look, &icons::LISTS, "List", "", [list]));

    let days = WEEKDAYS.iter().enumerate().map(|(n, day)| {
        // A day it had can't go while it runs.
        let fixed = held && old.is_some_and(|block| block.days[n]);
        parts::day(look, day, form.days[n], fixed)
            .key(*day)
            .on_press(move |window: &mut Window| {
                if let Some(form) = self::form(window) {
                    form.days[n] = !form.days[n];
                }
            })
    });
    let about = match days_word(form.days) {
        words if words.is_empty() => "None".into(),
        words => words,
    };
    let days = parts::form_row(
        look,
        &icons::CALENDAR,
        "Days",
        &about,
        [row().gap(6.0).children(days)],
    );

    let missing = form.block(data).err();
    let (start, end) = form.times();
    let overnight = start.zip(end).is_some_and(|(start, end)| end < start);
    let mut on = form.days.iter().enumerate().filter(|(_, on)| **on);
    let about = match (on.next(), on.next()) {
        _ if !overnight => String::new(),
        (Some((day, _)), None) => format!("Ends on {}", WEEKDAYS[(day + 1) % 7]),
        _ => "Ends the next day".into(),
    };
    let start = parts::short_field(look, &form.start, "Start")
        .key("start-time")
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.start));
    let start = if held {
        start.disabled(true).opacity(0.5)
    } else {
        start
    };
    let end = parts::short_field(look, &form.end, "End")
        .key("end-time")
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.end));
    let to = text("to").font(font(13.0, 400.0, 20.0)).color(look.text2);
    let time = parts::form_row(look, &icons::CLOCK, "Time", &about, [start, to, end]);
    let when = parts::card(look)
        .child(days)
        .child(parts::form_line(look))
        .child(time);

    let least = holder.map_or(Level::Easy, |run| run.level);
    let levels = parts::levels(look, form.level, least, |window: &mut Window, level| {
        if let Some(form) = self::form(window) {
            form.level = level;
        }
    });
    let body = col().children(note).child(what).child(when).child(levels);

    let delete = old.map(|_| {
        let delete = parts::delete_button(look).on_press(Window::ask_to_delete);
        parts::off_when(held, delete)
    });
    let save = parts::button(look, Kind::Main, None, "Save")
        .key("save")
        .on_press(Window::save_block);
    let foot = Foot {
        delete,
        missing,
        save: Some(parts::off_when(missing.is_some(), save)),
    };
    let title = match old {
        Some(_) => "Edit scheduled block",
        None => "Schedule a block",
    };
    window::sheet(look, title, body, foot)
}
