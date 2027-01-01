//! The small parts every screen is made of. Each gives back an element, and
//! the caller says what a press does.

use rune::{Color, Cx, Drag, El, HelpLook, Icon, Tx, col, el, icon, row, text};

use crate::look::{self, Look, Ramp, Tone};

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
    icon_tip(segment(look, on), name).w(42.0).child(
        icon(picture, 17.0)
            .color(if on { look.text } else { look.text2 })
            .group_color(look.text),
    )
}

fn segment(look: &Look, on: bool) -> El {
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

/// A white card on the page.
pub fn card(look: &Look) -> El {
    look.raise(col().radius(18.0).fill(look.card))
}

/// A card that says there is nothing here, and what to do about it.
pub fn empty(look: &Look, tile: El, heading: &str, words: &str, action: El) -> El {
    card(look).child(
        row()
            .px(18.0)
            .py(20.0)
            .gap(16.0)
            .items_center()
            .child(tile)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(heading).font(look::font(16.0, 700.0, 20.0)))
                    .child(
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
    /// On a block card, the one most people want.
    White(Tone),
    /// On a block card.
    Clear,
}

pub fn button(look: &Look, kind: Kind, picture: Option<&'static Icon>, words: &str) -> El {
    let (button, color) = face(look, kind);
    button
        .px(15.0)
        .children(picture.map(|picture| icon(picture, 16.0).color(color)))
        .child(text(words).font(look::font(13.0, 600.0, 20.0)).color(color))
}

/// A round button with only an icon.
pub fn icon_button(look: &Look, kind: Kind, picture: &'static Icon, name: &str) -> El {
    let (button, color) = face(look, kind);
    icon_tip(button, name)
        .w(34.0)
        .child(icon(picture, 16.0).color(color))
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
    }
}

/// The lengths of a break, in minutes.
const SHORTEST: u8 = 5;
const LONGEST: u8 = 30;
const STEP: u8 = 5;
/// The bar reaches past the middle of the handle at its two ends.
const BEFORE: f32 = 26.0;
const AFTER: f32 = 12.0;

/// Picks the length of a break, on a block card.
pub fn slider<S: 'static>(
    tone: &Tone,
    minutes: u8,
    pick: impl Fn(&mut S, u8, &mut Tx) + Copy + 'static,
) -> El {
    let part = |minutes: u8| f32::from(minutes - SHORTEST) / f32::from(LONGEST - SHORTEST);
    let white = Color::WHITE;
    let end = |minutes: u8| {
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
    let dots = (SHORTEST..=LONGEST).step_by(STEP.into()).map(|dot| {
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
        .box_shadow(look::edge(3.5, tone.ramp.0));
    let bar = || el().h(14.0).radius(7.0);
    let track = el()
        .key("length")
        .role("slider")
        .label("Break length")
        .range_value(minutes.into(), SHORTEST.into(), LONGEST.into())
        .range_step(STEP.into())
        .a11y_value(format!("{minutes} minutes"))
        .on_drag(move |state: &mut S, drag: &mut Drag, tx: &mut Tx| {
            let part = (drag.x - BEFORE) / (drag.w - BEFORE - AFTER);
            let steps = part.clamp(0.0, 1.0) * f32::from((LONGEST - SHORTEST) / STEP);
            pick(state, SHORTEST + steps.round() as u8 * STEP, tx);
        })
        .on_step(move |state: &mut S, steps, tx: &mut Tx| {
            let minutes = i32::from(minutes) + steps * i32::from(STEP);
            pick(
                state,
                minutes.clamp(SHORTEST.into(), LONGEST.into()) as u8,
                tx,
            );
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
