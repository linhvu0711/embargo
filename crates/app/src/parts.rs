//! The small parts every screen is made of. Each gives back an element, and
//! the caller says what a press does.

use rune::{Color, Cx, El, HelpLook, Icon, col, el, icon, row};

use crate::look::{self, Look, Ramp};

/// Seconds the pointer rests on an icon before its words show.
const TIP_DELAY: f64 = 0.35;

/// An icon on a colored square. 160 degrees, as the prototype.
pub fn tile(picture: &'static Icon, ramp: Ramp) -> El {
    let Ramp(_, lower) = ramp;
    el().size(36.0, 36.0)
        .center()
        .radius(11.0)
        .linear_gradient(160_f32.to_radians(), ramp.stops(1.0))
        .box_shadow(look::shine(Color::WHITE.alpha(0.35)))
        .box_shadow(look::cast(1.0, 3.0, lower.alpha(0.35)))
        .child(icon(picture, 19.0).color(Color::WHITE))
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
