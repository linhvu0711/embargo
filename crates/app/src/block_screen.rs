//! The plain screen that shows in place of a blocked app.

use embargo_core::Why;
use embargo_mac::{Cover, Place, Rect};
use rune::tok::{self, TextStyle, radius, space, type_};
use rune::{Align, App, Cx, El, OverlayHandle, OverlayPlacement, OverlaySpec, col, row, text};

const HEADING: TextStyle = TextStyle::new(22.0, 600.0);

/// A handle that any thread can use.
#[derive(Clone)]
pub struct BlockScreen(OverlayHandle<State>);

#[derive(Default)]
pub struct State {
    pub cover: Option<Cover>,
    screen: Option<BlockScreen>,
}

impl BlockScreen {
    pub fn add_to<S: 'static>(app: &mut App<S>) -> Self {
        let spec = OverlaySpec::new("block-screen", (480.0, 220.0), view).interactive(true);
        let screen = Self(app.overlay(spec, State::default()));
        let own = screen.clone();
        screen.0.update(|state, _| state.screen = Some(own));
        screen
    }

    pub fn cover(&self, cover: Cover) {
        let Place::Middle(Rect {
            x,
            y,
            width,
            height,
        }) = cover.place;
        self.0.set_placement(Some(OverlayPlacement::Rect {
            x: x as f32,
            y: y as f32,
            width: width as f32,
            height: height as f32,
        }));
        self.0.update(|state, _| state.cover = Some(cover));
        self.0.show();
    }

    pub fn uncover(&self) {
        self.0.hide();
    }
}

fn line(cover: &Cover) -> String {
    match cover.why {
        Why::App => "Embargo is blocking this app.".into(),
        Why::CantSay => format!("{} can't tell Embargo which site is open.", cover.app),
        Why::NotAllowed => "Embargo isn't allowed to see its pages. Allow it in System Settings, \
                            Privacy & Security, Automation."
            .into(),
        Why::SwapFailed => "Embargo couldn't swap a blocked page.".into(),
    }
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = tok::theme(cx.system_dark());
    let card = col()
        .key("card")
        .w_full()
        .h_full()
        .center()
        .gap(space::S3)
        .px(space::S6)
        .radius(radius::LG)
        .fill(theme.bg)
        .border(1.0, theme.card_border);
    let Some(cover) = &state.cover else {
        return card;
    };
    card.child(
        text(format!("{} is blocked", cover.app))
            .key("title")
            .font(HEADING)
            .color(theme.text),
    )
    .child(
        text(line(cover))
            .key("line")
            .font(type_::BODY)
            .color(theme.text_secondary)
            .wrap()
            .align(Align::Center),
    )
    .child(
        row()
            .key("close")
            .role("button")
            .label("Close")
            .h(28.0)
            .px(space::S3)
            .center()
            .radius(radius::MD)
            .fill(theme.card)
            .border(1.0, theme.card_border)
            .on_press(|state: &mut State| {
                if let Some(screen) = &state.screen {
                    screen.uncover();
                }
            })
            .child(text("Close").font(type_::LABEL).color(theme.text)),
    )
}
