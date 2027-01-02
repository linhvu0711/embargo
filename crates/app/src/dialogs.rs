//! The questions Embargo asks before it does something.

use embargo_core::{BlockId, Level, ListId, ScheduledId};
use rune::text::TextWrap;
use rune::{Align, El, col, row, text};

use crate::icons;
use crate::look::{Look, Ramp, font, title};
use crate::model::{Data, Looks};
use crate::parts::{self, Kind, button};
use crate::window::Window;

#[derive(Clone, Copy, PartialEq)]
pub enum Dialog {
    /// End a Locked block with the emergency pass.
    Pass(BlockId),
    /// Close the form, and lose what the person changed in it.
    Discard,
    DeleteBlock(ScheduledId),
    DeleteList(ListId),
    /// The list can't go while a scheduled block uses it.
    ListInUse(ListId),
}

struct Question {
    tile: El,
    heading: String,
    words: String,
    /// Only closes the question.
    no: El,
    yes: El,
}

/// Asks about the emergency pass, to end this block. None when the block is
/// over.
pub(crate) fn pass_words(data: &Data, id: BlockId) -> Option<(String, String)> {
    let block = data.running.iter().find(|block| block.id == id)?;
    let locked = data.running.iter().filter(|run| run.level == Level::Locked);
    let what = if locked.count() > 1 {
        "every Locked block"
    } else {
        "it"
    };
    let next = data.next_pass;
    Some((
        format!("This block is locked until {}", block.end.clock()),
        format!(
            "Your emergency pass can end {what} now. You get one a week, \
             so the next one comes on {} {}.",
            next.weekday(),
            next.date()
        ),
    ))
}

/// The open question. None also when the thing it asks about is gone.
pub(crate) fn dialog(window: &Window, look: &Look) -> Option<El> {
    let data = &window.data;
    let cancel = || button(look, Kind::Plain, None, "Cancel");
    let delete = || button(look, Kind::Danger, None, "Delete").key("yes");
    let trash = || parts::large_tile(&icons::TRASH, Ramp::red());
    let question = match window.dialog? {
        Dialog::Pass(id) => {
            let (heading, words) = pass_words(data, id)?;
            Question {
                tile: parts::large_tile(&icons::LOCKED, Level::Locked.tone().ramp),
                heading,
                words,
                no: button(look, Kind::Main, None, "Keep the block"),
                yes: button(look, Kind::Danger, None, "Use emergency pass")
                    .key("yes")
                    .on_press(move |window: &mut Window| window.end_locked(id)),
            }
        }
        Dialog::Discard => Question {
            tile: parts::large_tile(&icons::PEN, Ramp::blue()),
            heading: "Discard your changes?".into(),
            words: "You have not saved them yet.".into(),
            no: button(look, Kind::Main, None, "Keep editing"),
            yes: button(look, Kind::Danger, None, "Discard")
                .key("yes")
                .on_press(Window::close_sheet),
        },
        Dialog::DeleteBlock(id) => Question {
            tile: trash(),
            heading: format!("Delete {}?", data.scheduled(id)?.name),
            words: "It stops starting by itself. The list stays.".into(),
            no: cancel(),
            yes: delete().on_press(move |window: &mut Window| window.delete_block(id)),
        },
        Dialog::DeleteList(id) => Question {
            tile: trash(),
            heading: format!("Delete {}?", data.list(id)?.name),
            words: "No scheduled block uses it.".into(),
            no: cancel(),
            yes: delete().on_press(move |window: &mut Window| window.delete_list(id)),
        },
        Dialog::ListInUse(id) => {
            let users: Vec<_> = data.users(id).collect();
            let names: Vec<_> = users.iter().map(|block| block.name.as_str()).collect();
            let names = names.join(" and ");
            let (use_it, them, go) = match users[..] {
                [_] => ("uses", "it", format!("Open {names}")),
                _ => ("use", "them", "Show them".into()),
            };
            let only = match users[..] {
                [block] => Some(block.id),
                _ => None,
            };
            Question {
                tile: parts::large_tile(&icons::CALENDAR, Ramp::blue()),
                heading: format!("{names} {use_it} this list"),
                words: format!(
                    "Pick another list for {them} first. Then you can delete {}.",
                    data.list(id)?.name
                ),
                no: cancel(),
                yes: button(look, Kind::Main, None, &go)
                    .key("yes")
                    .on_press(move |window: &mut Window| window.show_scheduled(only)),
            }
        }
    };
    Some(draw(look, question))
}

fn draw(look: &Look, question: Question) -> El {
    let button = |button: El| button.grow(1.0).h(38.0).radius(19.0);
    let heading = text(&question.heading)
        .role("heading")
        .font(title(17.0, 700.0, 22.0))
        .align(Align::Center)
        .wrap()
        .mb(6.0);
    let words = text(question.words)
        .font(font(13.0, 400.0, 20.0))
        .color(look.text2)
        .align(Align::Center)
        .wrap()
        .text_wrap(TextWrap::Balance)
        .mb(18.0);
    look.float(col())
        .role("dialog")
        .label(question.heading)
        .w(380.0)
        .pt(24.0)
        .px(22.0)
        .pb(20.0)
        .items_center()
        .radius(24.0)
        .fill(look.page)
        .child(question.tile.mb(14.0))
        .child(heading)
        .child(words)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(button(question.no).key("no").on_press(Window::dismiss))
                .child(button(question.yes)),
        )
}
