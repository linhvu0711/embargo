//! The small parts every screen is made of. Each gives back an element, and
//! the caller says what a press does.

use std::f32::consts::PI;

use embargo_core::BreakLength;
use rune::{
    Align, BackdropBlur, Color, Curve, Cx, Drag, Easing, El, HasPopup, HelpLook, Icon, ScrollSpec,
    Shadow, Side, TextEdit, Transition, Tx, col, el, icon, row, text, text_input,
};

use crate::icons;
use crate::look::{self, Look, Ramp, Tone};
use crate::model::Level;

/// Seconds the pointer rests on an icon before its words show.
const TIP_DELAY: f64 = 0.35;

/// An icon on a colored square.
pub fn tile(picture: &'static Icon, ramp: Ramp) -> El {
    square(picture, ramp, 36.0, 11.0, 19.0)
}

pub fn large_tile(picture: &'static Icon, ramp: Ramp) -> El {
    square(picture, ramp, 52.0, 16.0, 27.0)
}

fn square(picture: &'static Icon, ramp: Ramp, side: f32, radius: f32, inner: f32) -> El {
    let Ramp(_, lower) = ramp;
    el().size(side, side)
        .center()
        .radius(radius)
        .linear_gradient(160_f32.to_radians(), ramp.stops(1.0))
        .box_shadow(look::shine(Color::WHITE.alpha(0.35)))
        .box_shadow(look::cast(1.0, 3.0, lower.alpha(0.35)))
        .child(icon(picture, inner).color(Color::WHITE))
}

/// Embargo's own icon.
pub fn logo(side: f32) -> El {
    let light = Color::srgb(0xfe843d);
    let base = Ramp(Color::srgb(0xee4c27), Color::srgb(0x91052d));
    let fill = || {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(side * 0.235)
    };
    el().size(side, side)
        .center()
        .radius(side * 0.235)
        .linear_gradient(165_f32.to_radians(), base.stops(1.0))
        .box_shadow(look::shine(Color::WHITE.alpha(0.5)))
        .box_shadow(look::cast(2.0, 6.0, Color::srgb(0x860f23).alpha(0.35)))
        .child(fill().radial_gradient(
            [0.3, 0.08],
            [0.9 * side, 0.8 * side],
            [(0.0, light), (1.0, light.alpha(0.0))],
        ))
        .child(icon(&icons::MARK, side * 0.66).color(Color::WHITE))
}

/// The box around the choices of a segmented control.
pub fn segmented(look: &Look, name: &str) -> El {
    row()
        .role("radiogroup")
        .label(name)
        .focus_group()
        .padding(3.0)
        .gap(1.0)
        .radius(13.0)
        .fill(look.fill)
}

/// A choice that is only an icon.
pub fn icon_segment(look: &Look, picture: &'static Icon, name: &str, on: bool) -> El {
    icon_tip(blank_segment(look, on), name).w(42.0).child(
        icon(picture, 17.0)
            .color(if on { look.text } else { look.text2 })
            .group_color(look.text),
    )
}

pub fn segment(look: &Look, words: &str, on: bool) -> El {
    let color = if on { look.text } else { look.text2 };
    blank_segment(look, on).grow(1.0).px(11.0).child(
        text(words)
            .font(look::font(13.0, 600.0, 20.0))
            .color(color)
            .group_color(look.text),
    )
}

/// A chosen level has its own color.
pub fn level_segment(look: &Look, level: Level, on: bool) -> El {
    let tone = level.tone();
    let (segment, color, hover, mark) = if on {
        let segment =
            blank_segment(look, on).linear_gradient(PI, Ramp(tone.ramp.0, tone.button).stops(1.0));
        (segment, Color::WHITE, Color::WHITE, Color::WHITE)
    } else {
        let mark = tone.tint[usize::from(look.dark)];
        (blank_segment(look, on), look.text2, look.text, mark)
    };
    segment
        .grow(1.0)
        .px(11.0)
        .child(icon(level.icon(), 15.0).color(mark))
        .child(
            text(level.name())
                .font(look::font(13.0, 600.0, 20.0))
                .color(color)
                .group_color(hover),
        )
}

fn blank_segment(look: &Look, on: bool) -> El {
    let part = row()
        .role("radio")
        .checked(on)
        .hover_group()
        .h(30.0)
        .center()
        .gap(6.0)
        .radius(10.0);
    if !on {
        return part;
    }
    part.fill(look.segment)
        .box_shadow(look::edge(0.5, Color::BLACK.alpha(0.07)))
        .box_shadow(look::cast(1.0, 4.0, Color::BLACK.alpha(0.15)))
}

/// Names a control that has only an icon, for VoiceOver and on hover.
fn icon_tip(control: El, name: &str) -> El {
    control.label(name).help(name)
}

/// How the words of an icon look in this window.
pub fn tips<S>(look: &Look, cx: &mut Cx<S>) {
    cx.help_look(
        HelpLook::system(look.dark)
            .fill(look.ink)
            .ink(look.ink_text)
            .ring(0.0, look.ink)
            .radius(8.0)
            .padding(9.0, 3.0)
            .font(look::font(12.0, 500.0, 18.0))
            .gap(7.0)
            .delay(TIP_DELAY)
            .on_focus(true),
    );
}

/// Names a part of a page.
pub fn heading(words: &str) -> El {
    let words = text(words)
        .role("heading")
        .font(look::title(15.0, 600.0, 20.0))
        .grow(1.0);
    row().mt(24.0).mb(10.0).ml(2.0).items_center().child(words)
}

/// Above a row of a card, from `left`.
pub fn row_line(look: &Look, left: f32) -> El {
    el().pin(Some(left), Some(0.0), Some(16.0), None)
        .h(1.0)
        .fill(look.line)
}

/// Where the line starts between two rows: under their words.
pub const BESIDE_TILE: f32 = 65.0;

/// A row of a card: a tile, a name, and below it what there is to say. The
/// caller adds what stands at its end.
pub fn tile_row(look: &Look, tile: El, name: &str, words: Option<El>) -> El {
    let words = words.map(|words| {
        words
            .font(look::font(12.0, 400.0, 17.0))
            .color(look.text2)
            .wrap()
    });
    row()
        .min_h(60.0)
        .px(16.0)
        .py(10.0)
        .gap(13.0)
        .items_center()
        .child(tile)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(name).font(look::font(14.0, 600.0, 20.0).tracking(-0.07)))
                .children(words),
        )
}

/// A white card on the page.
pub fn card(look: &Look) -> El {
    look.raise(col().radius(18.0).fill(look.card))
}

/// A card that says there is nothing here, and what to do about it.
pub fn empty(look: &Look, tile: El, heading: &str, words: &str, action: El) -> El {
    let heading = text(heading).font(look::font(16.0, 700.0, 20.0));
    missing(look, tile, heading, words, action)
}

/// The same in a form.
pub fn missing(look: &Look, tile: El, heading: El, words: &str, action: El) -> El {
    card(look).child(
        row()
            .px(18.0)
            .py(20.0)
            .gap(16.0)
            .items_center()
            .child(tile)
            .child(
                col().grow(1.0).min_w(0.0).child(heading).child(
                    text(words)
                        .font(look::font(13.0, 400.0, 20.0))
                        .color(look.text2)
                        .wrap(),
                ),
            )
            .child(action),
    )
}

/// What a button looks like.
#[derive(Clone, Copy)]
pub enum Kind {
    Plain,
    /// The one most people want.
    Main,
    /// Starts a block on this level.
    Level(Tone),
    /// On a block card, the one most people want.
    White(Tone),
    /// On a block card.
    Clear,
    /// Takes something away.
    Danger,
}

pub fn button(look: &Look, kind: Kind, picture: Option<&'static Icon>, words: &str) -> El {
    let (button, color) = face(look, kind);
    button
        .px(15.0)
        .children(picture.map(|picture| icon(picture, 16.0).color(color)))
        .child(text(words).font(look::font(13.0, 600.0, 20.0)).color(color))
}

/// A small round button that takes one thing out of a form.
pub fn remove_button(look: &Look, name: &str) -> El {
    icon_tip(row().role("button").center(), name)
        .size(26.0, 26.0)
        .radius(13.0)
        .fill(look.fill_hover)
        .hover_fill(look.off)
        .child(icon(&icons::X, 14.0).color(look.text))
}

/// A round button with only an icon.
pub fn icon_button(look: &Look, kind: Kind, picture: &'static Icon, name: &str) -> El {
    let (button, color) = face(look, kind);
    icon_tip(button, name)
        .w(34.0)
        .child(icon(picture, 16.0).color(color))
}

/// Goes back one step.
pub fn back_button(look: &Look) -> El {
    let (button, _) = face(look, Kind::Plain);
    icon_tip(button, "Back")
        .key("back")
        .w(34.0)
        .hover_group()
        .child(
            icon(&icons::BACK, 14.0)
                .color(look.text2)
                .group_color(look.text),
        )
}

/// Turns into a check once the words are copied.
pub fn copy_button(look: &Look, name: &str, copied: bool) -> El {
    if !copied {
        return icon_button(look, Kind::Plain, &icons::COPY, name);
    }
    let (button, _) = face(look, Kind::Plain);
    icon_tip(button, "Copied")
        .w(34.0)
        .child(icon(&icons::CHECK, 16.0).color(look.on))
}

/// At the left end of a form, for the thing that is open.
pub fn delete_button(look: &Look) -> El {
    icon_button(look, Kind::Danger, &icons::TRASH, "Delete")
        .key("delete")
        .help_side(Side::Top)
}

/// A button of the block screen, as wide as it can be.
pub fn tall_button(look: &Look, kind: Kind, picture: Option<&'static Icon>, words: &str) -> El {
    let (button, color) = face(look, kind);
    button
        .h(42.0)
        .px(8.0)
        .radius(21.0)
        .grow(1.0)
        .children(picture.map(|picture| icon(picture, 16.0).color(color)))
        .child(text(words).font(look::font(14.0, 600.0, 20.0)).color(color))
}

/// The large button at the end of a form.
pub fn large_button(look: &Look, kind: Kind, picture: Option<&'static Icon>, words: &str) -> El {
    let (button, color) = face(look, kind);
    button
        .h(42.0)
        .px(22.0)
        .radius(21.0)
        .children(picture.map(|picture| icon(picture, 18.0).color(color)))
        .child(text(words).font(look::font(14.5, 600.0, 20.0)).color(color))
}

/// The button that opens a menu, with what is chosen on it.
pub fn select(look: &Look, chosen: El, open: bool) -> El {
    let (button, _) = face(look, Kind::Plain);
    button
        .has_popup(HasPopup::Listbox)
        .expanded(open)
        .min_w(170.0)
        .pl(14.0)
        .pr(12.0)
        .justify_between()
        .child(chosen.shrink())
        .child(icon(&icons::DOWN, 14.0).color(look.text2))
}

/// A menu under the button with this key. It is at least this wide.
pub fn menu(look: &Look, button: &str, width: f32) -> El {
    choices(look, button)
        .min_w(width)
        .focus_return(button)
        .focus_group()
}

/// How a sheet or a menu opens: it grows from a little below its size. Rune
/// leaves the growth out with Reduce Motion on.
pub fn growing(part: El, from: f32) -> El {
    part.transition(Transition::scale(from)).transition_motion(
        Curve::tween(0.18, Easing::cubic(0.2, 0.9, 0.3, 1.0)),
        Curve::tween(0.14, Easing::EASE_OUT),
    )
}

/// The box of a menu, under the control with this key.
pub fn choices(look: &Look, control: &str) -> El {
    growing(look.float(col()), 0.97)
        .role("listbox")
        .anchored(control, Side::Bottom, Align::End, 5.0)
        .max_h(248.0)
        .padding(6.0)
        .radius(15.0)
        .fill(look.glass)
        .backdrop_blur(BackdropBlur::new(30.0).saturate(1.5))
        .scroll(ScrollSpec::default())
}

/// A line of a menu.
pub fn option(look: &Look, pictures: El, words: &str, on: bool) -> El {
    let check = icon(&icons::CHECK, 14.0)
        .color(look.text)
        .group_color(look.ink_text);
    choice(look, false)
        .a11y_selected(on)
        .child(el().w(14.0).children(on.then_some(check)))
        .child(pictures)
        .child(choice_words(look, words, false))
}

/// A line of what a search found. The arrow keys light one up.
pub fn result(look: &Look, picture: El, words: &str, kind: &str, lit: bool) -> El {
    let dim = look.ink_text.alpha(0.7);
    choice(look, lit)
        .a11y_selected(lit)
        // The person goes on typing.
        .preserve_focus_on_press(true)
        .focusable(false)
        .child(picture)
        .child(choice_words(look, words, lit).grow(1.0))
        .child(
            text(kind)
                .font(look::font(13.0, 500.0, 20.0))
                .color(if lit { dim } else { look.text2 })
                .group_color(dim),
        )
}

fn choice(look: &Look, lit: bool) -> El {
    let line = row()
        .role("option")
        .hover_group()
        .h(36.0)
        .pl(8.0)
        .pr(12.0)
        .gap(9.0)
        .items_center()
        .radius(10.0)
        .hover_fill(look.ink);
    if lit { line.fill(look.ink) } else { line }
}

fn choice_words(look: &Look, words: &str, lit: bool) -> El {
    text(words)
        .font(look::font(13.0, 500.0, 20.0))
        .color(if lit { look.ink_text } else { look.text })
        .group_color(look.ink_text)
        .nowrap()
}

/// A line of the menu under the menu bar icon, with small words at its end.
pub fn menu_row(look: &Look, picture: &'static Icon, words: &str, end: &str) -> El {
    let dim = look.ink_text.alpha(0.75);
    let small = text(end)
        .font(look::font(13.0, 500.0, 20.0))
        .color(look.text2)
        .group_color(dim);
    row()
        .role("button")
        .hover_group()
        .h(32.0)
        .px(9.0)
        .gap(9.0)
        .items_center()
        .radius(10.0)
        .hover_fill(look.ink)
        .child(icon(picture, 16.0).color(look.text2).group_color(dim))
        .child(
            text(words)
                .font(look::font(13.0, 500.0, 20.0))
                .color(look.text)
                .group_color(look.ink_text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(small)
}

/// Text to type in. `hint` shows while it is empty.
pub fn field(look: &Look, typed: &TextEdit, name: &str, hint: &str) -> El {
    let weight = if typed.text.is_empty() { 400.0 } else { 500.0 };
    text_input(typed, look::font(13.0, weight, 20.0))
        .single_line()
        .label(name)
        .placeholder(hint, look.text2)
        .color(look.text)
        .h(36.0)
        .px(12.0)
        .align_y(Align::Center)
        .radius(11.0)
        .fill(look.fill)
        .focus_within_ring(2.0, -2.0, look.focus)
}

/// A field that stands on the page by itself.
pub fn large_field(look: &Look, typed: &TextEdit, name: &str, hint: &str) -> El {
    let field = field(look, typed, name, hint)
        .h(40.0)
        // Half a point lower, as Chromium draws it.
        .pt(1.0)
        .fill(look.card);
    look.raise(field)
}

/// A field for a few digits.
pub fn short_field(look: &Look, typed: &TextEdit, name: &str) -> El {
    field(look, typed, name, "")
        .font(look::font(14.0, 600.0, 20.0).features("tnum"))
        .w(74.0)
        .align(Align::Center)
        .select_all_on_focus(true)
}

/// A field with a red line in it when a person has to change what it holds.
pub fn red_when(wrong: bool, look: &Look, field: El) -> El {
    if wrong {
        let line = Shadow {
            inset: true,
            ..look::edge(2.0, look.red)
        };
        // The line that shows where the person types is red too.
        field
            .box_shadow(line)
            .focus_within_ring(2.0, -2.0, look.red)
    } else {
        field
    }
}

/// How far the light in the corner of a chosen level reaches.
const LEVEL_LIGHT: [f32; 2] = [143.0, 125.0];

/// Picks a level in a form. Those below `least` can't be picked.
pub fn levels<S: 'static>(
    look: &Look,
    chosen: Level,
    least: Level,
    pick: impl Fn(&mut S, Level) + Copy + 'static,
) -> El {
    let choices = Level::ALL.map(|level| {
        let on = level == chosen;
        let tone = level.tone();
        let (name, about) = if on {
            (Color::WHITE, Color::WHITE.alpha(0.91))
        } else {
            (look.text, look.text2)
        };
        let tile = if on {
            let back = el().size(36.0, 36.0).center().radius(11.0);
            back.fill(Color::WHITE.alpha(0.2))
                .child(icon(level.icon(), 19.0).color(Color::WHITE))
        } else {
            tile(level.icon(), tone.ramp)
        };
        let words = col()
            .child(
                text(level.name())
                    .font(look::font(14.5, 700.0, 20.0))
                    .color(name),
            )
            .child(
                text(level.words())
                    .font(look::font(12.0, 400.0, 16.0))
                    .color(about)
                    .wrap(),
            );
        let choice = col()
            .key(level.name())
            .role("radio")
            .checked(on)
            .gap(9.0)
            .padding(13.0)
            .radius(18.0)
            .on_press(move |state: &mut S| pick(state, level));
        let choice = if on {
            let light = [(0.0, tone.light), (1.0, tone.light.alpha(0.0))];
            choice
                .linear_gradient(165_f32.to_radians(), tone.ramp.stops(1.0))
                .box_shadow(look::shine(Color::WHITE.alpha(0.4)))
                .box_shadow(look::cast(6.0, 18.0, tone.ramp.0.alpha(0.35)))
                .child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .radius(18.0)
                        .radial_gradient([0.2, 0.0], LEVEL_LIGHT, light),
                )
        } else {
            look.raise(choice.fill(look.card))
        };
        off_when(level < least, choice.child(tile).child(words))
    });
    el().role("radiogroup")
        .label("Level")
        .focus_group()
        .equal_columns(3)
        .gap(10.0)
        .children(choices)
}

/// A day of the week in a form, by its first letter. A `fixed` one stays as it
/// is.
pub fn day(look: &Look, name: &str, on: bool, fixed: bool) -> El {
    let (back, hover, color) = if on {
        (look.ink, look.ink, look.ink_text)
    } else {
        (look.fill, look.fill_hover, look.text2)
    };
    let day = el()
        .role("button")
        .label(name)
        .checked(on)
        .size(34.0, 34.0)
        .center()
        .radius(17.0)
        .fill(back)
        .hover_fill(hover)
        .child(
            text(&name[..1])
                .font(look::font(13.0, 600.0, 20.0))
                .color(color),
        );
    if fixed {
        day.disabled(true).opacity(0.55)
    } else {
        day
    }
}

/// A few words of advice at the top of a form.
pub fn note(look: &Look, picture: &'static Icon, words: &str) -> El {
    advice(look.fill, icon(picture, 18.0).color(look.text2), words)
}

/// Its words are as small as those of the warning.
pub fn warning_button(look: &Look, words: &str) -> El {
    let (button, color) = face(look, Kind::Main);
    button
        .px(15.0)
        .child(text(words).font(look::font(12.5, 600.0, 18.0)).color(color))
}

/// Something that doesn't work, and the button that leads to the fix.
pub fn warning(look: &Look, words: &str, button: El) -> El {
    let picture = icon(&icons::WARN, 18.0).color(look.warm_text);
    advice(look.warm_soft, picture, words).child(button)
}

fn advice(fill: Color, picture: El, words: &str) -> El {
    row()
        .px(13.0)
        .py(11.0)
        .gap(11.0)
        .items_center()
        .radius(14.0)
        .fill(fill)
        .child(picture)
        .child(
            text(words)
                .font(look::font(12.5, 400.0, 18.0))
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

/// A line of a form on a card: what it is about, small words under that, and
/// the control.
pub fn form_row(
    look: &Look,
    picture: &'static Icon,
    name: &str,
    about: &str,
    control: impl IntoIterator<Item = El>,
) -> El {
    let about = (!about.is_empty()).then(|| {
        text(about)
            .font(look::font(12.0, 400.0, 16.0))
            .color(look.text2)
    });
    row()
        .min_h(54.0)
        .px(14.0)
        .py(9.0)
        .gap(11.0)
        .items_center()
        .child(icon(picture, 18.0).color(look.text2))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(name).font(look::font(13.0, 600.0, 20.0)))
                .children(about),
        )
        .children(control)
}

/// The line between two rows of a form.
pub fn form_line(look: &Look) -> El {
    el().h(1.0).mb(-1.0).ml(44.0).mr(14.0).fill(look.line)
}

pub fn switch(look: &Look, name: &str, on: bool) -> El {
    el().role("switch")
        .label(name)
        .checked(on)
        .size(44.0, 26.0)
        .radius(13.0)
        .fill(if on { look.on } else { look.off })
        .child(
            el().absolute(2.0, 2.0)
                .size(22.0, 22.0)
                .radius(11.0)
                .fill(Color::WHITE)
                .offset(if on { 18.0 } else { 0.0 }, 0.0)
                .box_shadow(look::cast(1.0, 3.0, Color::BLACK.alpha(0.3))),
        )
}

/// A few words in a small grey pill.
pub fn tag(look: &Look, words: &str) -> El {
    pill(look.fill).child(tag_words(words, look.text2))
}

/// The pill of a block that runs, in its color.
pub fn running_tag(tone: &Tone, words: &str) -> El {
    pill(tone.ramp.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(Color::WHITE))
        .child(tag_words(words, Color::WHITE))
}

fn pill(color: Color) -> El {
    row()
        .h(22.0)
        .px(9.0)
        .gap(5.0)
        .items_center()
        .radius(11.0)
        .fill(color)
}

fn tag_words(words: &str, color: Color) -> El {
    text(words)
        .font(look::font(11.5, 600.0, 20.0))
        .color(color)
        .nowrap()
}

/// macOS lets Embargo look.
pub fn allowed(look: &Look) -> El {
    row()
        .gap(5.0)
        .items_center()
        .child(icon(&icons::CHECK, 14.0).color(look.allowed))
        .child(
            text("Allowed")
                .font(look::font(12.0, 600.0, 20.0))
                .color(look.allowed)
                .nowrap(),
        )
}

/// A button that does nothing now, and looks it.
pub fn off_when(off: bool, button: El) -> El {
    if off {
        button.disabled(true).opacity(0.38)
    } else {
        button
    }
}

/// A button with nothing in it yet, and the color of its words.
fn face(look: &Look, kind: Kind) -> (El, Color) {
    let button = row()
        .role("button")
        .h(34.0)
        .gap(7.0)
        .center()
        .radius(17.0)
        .press_scale(0.97);
    match kind {
        Kind::Plain => (
            button.fill(look.fill).hover_fill(look.fill_hover),
            look.text,
        ),
        Kind::Main => (
            button.fill(look.ink).hover_fill(look.ink_hover),
            look.ink_text,
        ),
        Kind::Level(tone) => (
            button
                .linear_gradient(PI, Ramp(tone.ramp.0, tone.button).stops(1.0))
                .hover_brightness(1.07)
                .box_shadow(look::shine(Color::WHITE.alpha(0.4)))
                .box_shadow(look::cast(4.0, 14.0, tone.ramp.0.alpha(0.38))),
            Color::WHITE,
        ),
        Kind::White(tone) => (
            button
                .fill(Color::WHITE)
                .hover_fill(tone.pale)
                .box_shadow(look::cast(2.0, 8.0, Color::BLACK.alpha(0.16))),
            tone.deep,
        ),
        Kind::Clear => (
            button
                .fill(Color::WHITE.alpha(0.169))
                .hover_fill(Color::WHITE.alpha(0.259)),
            Color::WHITE,
        ),
        Kind::Danger => (
            button.fill(look.red_soft).hover_fill(look.red.alpha(0.2)),
            look.red,
        ),
    }
}

/// The lengths of a break, in minutes.
const SHORTEST: u32 = BreakLength::SHORTEST;
const LONGEST: u32 = BreakLength::LONGEST;
const STEP: u32 = BreakLength::STEP;
/// The bar reaches past the middle of the handle at its two ends.
const BEFORE: f32 = 26.0;
const AFTER: f32 = 12.0;

/// Picks the length of a break, on a block card.
pub fn slider<S: 'static>(
    tone: &Tone,
    minutes: u32,
    pick: impl Fn(&mut S, u32, &mut Tx) + Copy + 'static,
) -> El {
    let part = |minutes: u32| (minutes - SHORTEST) as f32 / (LONGEST - SHORTEST) as f32;
    let white = Color::WHITE;
    let end = |minutes: u32| {
        text(minutes.to_string())
            .font(look::font(12.0, 700.0, 20.0).features("tnum"))
            .color(white.alpha(0.9))
    };
    // Everything on the bar stands in a part of it as wide as the handle moves.
    let way = || el().pin(Some(BEFORE), Some(0.0), Some(AFTER), Some(0.0));
    let at = |part: f32, top: f32, side: f32| {
        el().pin(None, Some(top), None, None)
            .left_frac(part)
            .ml(-side / 2.0)
            .size(side, side)
            .radius(side / 2.0)
    };
    let dots = (SHORTEST..=LONGEST).step_by(STEP as usize).map(|dot| {
        let color = if dot < minutes {
            tone.ramp.0.alpha(0.55)
        } else {
            white.alpha(0.85)
        };
        at(part(dot), 13.0, 4.0).fill(color)
    });
    let handle = at(part(minutes), 3.0, 24.0)
        .fill(white)
        .hover_scale(1.1)
        .box_shadow(look::cast(3.0, 8.0, Color::BLACK.alpha(0.35)))
        .box_shadow(look::edge(4.5, white.alpha(0.35)))
        .box_shadow(look::edge(3.5, tone.ramp.0))
        .focus_ring(3.0, 3.5, white);
    let bar = || el().h(14.0).radius(7.0);
    let track = el()
        .key("length")
        .role("slider")
        .label("Break length")
        .range_value(minutes.into(), SHORTEST.into(), LONGEST.into())
        .range_step(STEP.into())
        .a11y_value(format!("{minutes} minutes"))
        .no_focus_ring()
        .on_drag(move |state: &mut S, drag: &mut Drag, tx: &mut Tx| {
            let part = (drag.x - BEFORE) / (drag.w - BEFORE - AFTER);
            let steps = part.clamp(0.0, 1.0) * ((LONGEST - SHORTEST) / STEP) as f32;
            pick(state, SHORTEST + steps.round() as u32 * STEP, tx);
        })
        .on_step(move |state: &mut S, steps, tx: &mut Tx| {
            let minutes = minutes.saturating_add_signed(steps * STEP as i32);
            pick(state, minutes.clamp(SHORTEST, LONGEST), tx);
        })
        .grow(1.0)
        .min_w(0.0)
        .h(30.0)
        .child(
            bar()
                .pin(Some(0.0), Some(8.0), Some(0.0), None)
                .fill(white.alpha(0.259))
                .border(1.0, white.alpha(0.18)),
        )
        .child(
            way()
                .child(
                    bar()
                        .pin(Some(-BEFORE), Some(8.0), None, None)
                        .right_frac(1.0 - part(minutes))
                        .fill(white),
                )
                .children(dots)
                .child(handle),
        );
    row()
        .gap(9.0)
        .items_center()
        .min_w(0.0)
        .child(end(SHORTEST))
        .child(track)
        .child(end(LONGEST))
}
