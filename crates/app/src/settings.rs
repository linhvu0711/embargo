//! The Settings page.

use rune::{El, Tx, col, row, text};

use crate::appearance::Appearance;
use crate::look::{Look, Ramp, font};
use crate::window::{self, Window};
use crate::{icons, parts};

pub fn page(window: &Window, look: &Look) -> El {
    let words = match window.appearance {
        Appearance::System => "Follows your Mac.",
        Appearance::Light => "Always light.",
        Appearance::Dark => "Always dark.",
    };
    let choices = [
        (Appearance::System, &icons::DISPLAY, "System"),
        (Appearance::Light, &icons::SUN, "Light"),
        (Appearance::Dark, &icons::MOON, "Dark"),
    ];
    let choices = choices.map(|(choice, picture, name)| {
        parts::icon_segment(look, picture, name, choice == window.appearance)
            .key(name)
            .on_press(move |window: &mut Window, tx: &mut Tx| window.set_appearance(choice, tx))
    });
    let card = parts::card(look).child(
        row()
            .min_h(60.0)
            .px(16.0)
            .py(10.0)
            .gap(13.0)
            .items_center()
            .child(parts::tile(&icons::HALF, Ramp::violet()))
            .child(
                col()
                    .grow(1.0)
                    .child(text("Appearance").font(font(14.0, 600.0, 20.0).tracking(-0.07)))
                    .child(text(words).font(font(12.0, 400.0, 17.0)).color(look.text2)),
            )
            .child(parts::segmented(look, "Appearance").children(choices)),
    );
    window::page("Settings", None, card)
}
