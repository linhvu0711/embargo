//! The scheduled blocks on the Blocks page: today as a strip, and each block
//! as a row. And the form for one of them.

use embargo_core::{Days, Hours, Level, ListId, Request, ScheduledHold, ScheduledId, WrongTime};
use rune::{Color, El, TextEdit, Tx, col, el, icon, row, text};

use crate::icons;
use crate::look::{self, Look, Ramp, Tone, font};
use crate::model::{Data, Looks, Running, Scheduled};
use crate::parts::{self, Kind};
use crate::time::{Moment, TimeOfDay, WEEKDAYS, days_word, read_time};
use crate::window::{self, Foot, Line, Sheet, Window};
use crate::{lists, marks};

/// Between two lanes of the strip.
const LANE_GAP: f32 = 3.0;

/// `width` is the page's.
pub fn section(window: &Window, look: &Look, width: f32) -> El {
    let data = &window.data;
    let heading = parts::heading("Scheduled");
    if data.scheduled.is_empty() {
        let words = "Pick the days and times, and Embargo starts the block for you.";
        let new = parts::button(look, Kind::Main, Some(&icons::CALENDAR), "Schedule one")
            .key("new-block")
            .on_press(|window: &mut Window| window.open_block(None));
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
        .on_press(|window: &mut Window| window.open_block(None))
        .h(30.0)
        .my(-5.0);

    let run = |block: &Scheduled| {
        let id = Some(block.id);
        data.running.iter().find(|run| run.scheduled == id)
    };
    let mut rows: Vec<_> = data
        .scheduled
        .iter()
        .map(|block| (block, run(block)))
        .collect();
    rows.sort_by_key(|(block, run)| {
        let next = block.next.map_or(i64::MAX, |next| next - data.now);
        (run.is_none(), !block.on, next)
    });
    let rows = rows.iter().enumerate().map(|(n, (block, run))| {
        let next = data.next.filter(|(id, _)| *id == block.id);
        let left = if n == 0 { 16.0 } else { parts::BESIDE_TILE };
        line_of(block, *run, next.map(|(_, start)| start), data, look)
            .child(parts::row_line(look, left))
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
        days_word(block.days.from_monday()),
        block.hours.start,
        block.hours.end,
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
    let pictures = list.map(|list| lists::pictures::<Window>(list, data, 4, letters));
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
        .on_press(move |window: &mut Window| window.open_block(Some(id)))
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
    let switch = match &block.hold {
        Some(hold) => {
            let (level, end) = (hold.least.name(), hold.until.time);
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
    let part = |moment: Moment| moment.part_of(data.now.day());
    let bar = |from: f32, until: f32, level, name| {
        let (left, right) = (from.max(0.0), until.min(1.0));
        (right > left).then_some(Bar {
            left,
            width: right - left,
            level,
            name,
            past: until <= part(data.now),
        })
    };
    let scheduled = data.scheduled.iter().filter(|block| block.on);
    let scheduled = scheduled.flat_map(|block| {
        let parts = block.hours.on_day(&block.days, data.now.day());
        parts.into_iter().filter_map(move |minutes| {
            let [from, until] = [minutes.start, minutes.end].map(|at| f32::from(at) / 1440.0);
            bar(from, until, block.level, &block.name)
        })
    });
    let others = data.running.iter().filter(|run| run.scheduled.is_none());
    let others = others.filter_map(|run| bar(part(run.start), part(run.end), run.level, &run.name));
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
    // Rune can't measure text here, so each letter counts as 6.6, as in the
    // prototype.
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

/// What a form holds, to see what the person changed.
#[derive(PartialEq)]
struct Draft {
    name: String,
    list: Option<ListId>,
    days: [bool; 7],
    start: String,
    end: String,
    level: Level,
}

/// What is wrong with the times in a form, and in which of the two fields.
struct WrongTimes {
    start: bool,
    end: bool,
    words: String,
}

pub struct BlockForm {
    /// None for a block that is not saved yet.
    pub(crate) id: Option<ScheduledId>,
    /// When the form opened.
    was: Draft,
    pub name: TextEdit,
    pub list: Option<ListId>,
    pub days: [bool; 7],
    pub start: TextEdit,
    pub end: TextEdit,
    level: Level,
}

impl BlockForm {
    pub fn new(data: &Data, id: Option<ScheduledId>) -> Self {
        let was = match id.and_then(|id| data.scheduled(id)) {
            Some(block) => Draft {
                name: block.name.clone(),
                list: Some(block.list),
                days: block.days.from_monday(),
                start: block.hours.start.to_string(),
                end: block.hours.end.to_string(),
                level: block.level,
            },
            None => Draft {
                name: String::new(),
                list: data.lists.first().map(|list| list.id),
                days: [true, true, true, true, true, false, false],
                start: "09:00".into(),
                end: "12:00".into(),
                level: Level::Hard,
            },
        };
        Self {
            id,
            name: TextEdit::new(was.name.as_str()),
            list: was.list,
            days: was.days,
            start: TextEdit::new(was.start.as_str()),
            end: TextEdit::new(was.end.as_str()),
            level: was.level,
            was,
        }
    }

    fn is_new(&self) -> bool {
        self.id.is_none()
    }

    fn draft(&self) -> Draft {
        Draft {
            name: self.name.text.clone(),
            list: self.list,
            days: self.days,
            start: self.start.text.clone(),
            end: self.end.text.clone(),
            level: self.level,
        }
    }

    pub fn changed(&self) -> bool {
        self.draft() != self.was
    }

    fn hold<'a>(&self, data: &'a Data) -> Option<&'a ScheduledHold> {
        data.scheduled(self.id?)?.hold.as_ref()
    }

    fn times(&self) -> (Option<TimeOfDay>, Option<TimeOfDay>) {
        let read = |field: &TextEdit| read_time(&field.text).ok();
        (read(&self.start), read(&self.end))
    }

    /// From when to when, or what is wrong with the times.
    fn hours(&self, data: &Data) -> Result<Hours, WrongTimes> {
        let wrong = |start, end, words: String| WrongTimes { start, end, words };
        let (start, end) = self.times();
        let (Some(start), Some(end)) = (start, end) else {
            let words = "Type a time like 09:30.";
            return Err(wrong(start.is_none(), end.is_none(), words.into()));
        };
        let hours = Hours::new(start, end)
            .map_err(|_| wrong(false, true, "Start and end are the same time.".into()))?;
        let Some(hold) = self.hold(data) else {
            return Ok(hours);
        };
        let Hours { start, end } = hold.hours;
        match hold.check_hours(hours) {
            Ok(()) => Ok(hours),
            Err(WrongTime::Start) => {
                let words = format!("While it runs, the start can only move earlier than {start}");
                // On the next day, a time of day after midnight is not earlier.
                let words = if hold.hours.ends_next_day() {
                    format!("{words}, and not past {end}.")
                } else {
                    format!("{words}.")
                };
                Err(wrong(true, false, words))
            }
            Err(WrongTime::End) => {
                let words = format!("While it runs, the end can only move later than {end}.");
                Err(wrong(false, true, words))
            }
        }
    }

    /// What to ask for, or what is still missing. Only what the person
    /// changed, since the command can change the block at the same time.
    pub(crate) fn request(&self, data: &Data) -> Result<Request, Line> {
        let name = self.name.text.trim();
        if name.is_empty() {
            return Err(Line::missing("Give it a name."));
        }
        let list = self.list.and_then(|id| data.list(id));
        let list = list
            .ok_or_else(|| Line::missing("Pick a list."))?
            .name
            .clone();
        let days = Days::try_from(self.days);
        let days = days.map_err(|_| Line::missing("Pick at least one day."))?;
        let Hours { start, end } = self.hours(data).map_err(|wrong| Line::wrong(wrong.words))?;
        let days = Some(days.to_string());
        let (start, end) = (start.to_string(), end.to_string());
        let level = self.level.to_string();
        if self.is_new() {
            return Ok(Request::NewScheduled {
                name: name.into(),
                list,
                days,
                start,
                end,
                level,
            });
        }
        let was = &self.was;
        let block = self
            .id
            .and_then(|id| data.scheduled(id))
            .map_or(&was.name, |block| &block.name);
        Ok(Request::ChangeScheduled {
            block: block.clone(),
            name: (name != was.name).then(|| name.into()),
            list: (self.list != was.list).then_some(list),
            days: days.filter(|_| self.days != was.days),
            start: (start != was.start).then_some(start),
            end: (end != was.end).then_some(end),
            level: (self.level != was.level).then_some(level),
        })
    }
}

/// The open form for a scheduled block.
fn form(window: &mut Window) -> Option<&mut BlockForm> {
    match window.sheets.last_mut() {
        Some(Sheet::Block(form)) => Some(form.as_mut()),
        _ => None,
    }
}

/// Changes what the form holds.
fn edit(window: &mut Window, change: impl FnOnce(&mut BlockForm)) {
    window.edited();
    if let Some(form) = form(window) {
        change(form);
    }
}

pub(crate) fn sheet(window: &Window, form: &BlockForm, look: &Look) -> El {
    let data = &window.data;
    let hold = form.hold(data);
    let held = hold.is_some();
    let note = hold.map(|hold| {
        let (level, end) = (hold.least.name(), hold.until.time);
        let words = format!(
            "This block is running on {level}. Until {end} you can make it stricter, not looser."
        );
        parts::note(look, hold.least.icon(), &words).key("note")
    });

    let name = parts::field(look, &form.name, "Name", "Morning work")
        .key("name")
        .w(270.0)
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.name))
        .on_input_change(|window: &mut Window, _: &mut Tx| window.edited());
    let name = if form.is_new() {
        name.autofocus()
    } else {
        name
    };
    let list = if data.lists.is_empty() {
        lists::new_button(look, Kind::Plain)
    } else {
        let select = Window::list_select(window, look, lists::IN_SHEET, form.list);
        parts::off_when(held, select)
    };
    let what = parts::card(look)
        .child(parts::form_row(look, &icons::PEN, "Name", "", [name]))
        .child(parts::form_line(look))
        .child(parts::form_row(look, &icons::LISTS, "List", "", [list]));

    let days = WEEKDAYS.iter().enumerate().map(|(n, day)| {
        // A day it had can't go while it runs.
        let fixed = hold.is_some_and(|hold| hold.days.from_monday()[n]);
        parts::day(look, day, form.days[n], fixed)
            .key(*day)
            .on_press(move |window: &mut Window| {
                edit(window, |form| form.days[n] = !form.days[n]);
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

    let missing = form.request(data).err();
    let (start, end) = form.times();
    let wrong = form.hours(data).err();
    let start_is_wrong = wrong.as_ref().is_some_and(|wrong| wrong.start);
    let end_is_wrong = wrong.is_some_and(|wrong| wrong.end);
    let hours = start.zip(end).map(|(start, end)| Hours::new(start, end));
    let overnight = matches!(hours, Some(Ok(hours)) if hours.ends_next_day());
    let mut on = form.days.iter().enumerate().filter(|(_, on)| **on);
    let about = match (on.next(), on.next()) {
        _ if !overnight => String::new(),
        (Some((day, _)), None) => format!("Ends on {}", WEEKDAYS[(day + 1) % 7]),
        _ => "Ends the next day".into(),
    };
    let start = parts::short_field(look, &form.start, "Start")
        .key("start-time")
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.start))
        .on_input_change(|window: &mut Window, _: &mut Tx| window.edited());
    let start = parts::red_when(start_is_wrong, look, start);
    let end = parts::short_field(look, &form.end, "End")
        .key("end-time")
        .on_edit_opt(|window: &mut Window| Some(&mut self::form(window)?.end))
        .on_input_change(|window: &mut Window, _: &mut Tx| window.edited());
    let end = parts::red_when(end_is_wrong, look, end);
    let to = text("to").font(font(13.0, 400.0, 20.0)).color(look.text2);
    let time = parts::form_row(look, &icons::CLOCK, "Time", &about, [start, to, end]);
    let when = parts::card(look)
        .child(days)
        .child(parts::form_line(look))
        .child(time);

    let least = hold.map_or(Level::Easy, |hold| hold.least);
    let levels = parts::levels(look, form.level, least, |window: &mut Window, level| {
        edit(window, |form| form.level = level);
    });
    let body = col().children(note).child(what).child(when).child(levels);

    let delete = (!form.is_new()).then(|| {
        let delete = parts::delete_button(look).on_press(Window::ask_to_delete);
        parts::off_when(held, delete)
    });
    let save = parts::button(look, Kind::Main, None, "Save")
        .key("save")
        .on_press(Window::save_block);
    let foot = Foot {
        delete,
        save: Some(parts::off_when(missing.is_some(), save)),
        line: missing,
    };
    let title = if form.is_new() {
        "Schedule a block"
    } else {
        "Edit scheduled block"
    };
    window::sheet(window, look, title, body, foot)
}
