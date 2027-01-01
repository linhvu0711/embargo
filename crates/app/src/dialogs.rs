//! The questions Embargo asks before it does something.

use rune::{Align, El, col, row, text};

use crate::icons;
use crate::look::{Look, Ramp, font, title};
use crate::parts::{self, Kind};
use crate::window::Window;

#[derive(Clone, Copy, PartialEq)]
pub enum Dialog {
    /// Close the sheet, and lose what the person changed in it.
    Discard,
}

pub fn dialog(window: &Window, look: &Look) -> Option<El> {
    Some(match window.dialog? {
        Dialog::Discard => question(
            look,
            parts::large_tile(&icons::PEN, Ramp::blue()),
            "Discard your changes?",
            "You have not saved them yet.",
            parts::button(look, Kind::Main, None, "Keep editing").key("keep-editing"),
            parts::button(look, Kind::Danger, None, "Discard")
                .key("discard")
                .on_press(Window::close_sheet),
        ),
    })
}

/// The first button only closes the question.
fn question(look: &Look, tile: El, heading: &str, words: &str, keep: El, go: El) -> El {
    let button = |button: El| button.grow(1.0).h(38.0).radius(19.0);
    look.float(col())
        .role("dialog")
        .label(heading)
        .w(350.0)
        .pt(24.0)
        .px(22.0)
        .pb(20.0)
        .items_center()
        .radius(24.0)
        .fill(look.page)
        .child(tile.mb(14.0))
        .child(
            text(heading)
                .role("heading")
                .font(title(17.0, 700.0, 22.0))
                .align(Align::Center)
                .wrap()
                .mb(6.0),
        )
        .child(
            text(words)
                .font(font(13.0, 400.0, 20.0))
                .color(look.text2)
                .align(Align::Center)
                .wrap()
                .mb(18.0),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(button(keep).on_press(Window::dismiss))
                .child(button(go)),
        )
}
