//! What macOS lets Embargo do, and the lines in Settings about what it doesn't.

use rune::El;

use crate::look::Look;
use crate::parts;
use crate::window::Window;

#[derive(Default, PartialEq)]
pub struct Permits {
    /// The person switched Embargo off under Login Items.
    pub stopped: bool,
    pub no_notices: bool,
    /// Each known browser on this Mac.
    pub browsers: Vec<Browser>,
}

#[derive(PartialEq)]
pub struct Browser {
    /// Its bundle ID.
    pub id: String,
    pub name: String,
    pub sight: Sight,
}

/// Whether Embargo may see which site is open in a browser.
#[derive(Clone, Copy, PartialEq)]
pub enum Sight {
    NotAsked,
    Allowed,
    Refused,
    /// The browser can't tell.
    CantSay,
}

impl Sight {
    /// The person can still allow it.
    pub(crate) fn can_be_allowed(self) -> bool {
        matches!(self, Self::NotAsked | Self::Refused)
    }
}

/// What the window wants from macOS.
pub enum Ask {
    /// The answer comes in `Window::permits`.
    Look,
    /// The same, but not while an older look still waits for macOS.
    LookEachSecond,
    /// macOS asks the person about this browser. Ends with
    /// `Window::browser_answered`.
    Allow(String),
    /// Opens the page where the person can allow this browser.
    BrowserSettings(String),
    LoginSettings,
    NoticeSettings,
}

const OPEN: &str = "Open System Settings";

/// One line for each thing that macOS doesn't let Embargo do.
pub(crate) fn lines(window: &Window, look: &Look) -> Vec<El> {
    let permits = &window.permits;
    let open = |key: &str, ask: fn() -> Ask| {
        parts::warning_button(look, OPEN)
            .key(key)
            .on_press(move |window: &mut Window| window.ask_macos(ask()))
    };
    let stopped = permits.stopped.then(|| {
        let words = "macOS stops Embargo from opening by itself, so your scheduled blocks may not \
                     start. Allow it under Login Items.";
        parts::warning(look, words, open("login-settings", || Ask::LoginSettings))
    });
    let no_notices = permits.no_notices.then(|| {
        let words = "Notifications are off. Blocks still work, but you get no notice before one \
                     starts.";
        parts::warning(look, words, open("notice-settings", || Ask::NoticeSettings))
    });
    let browsers = permits.browsers.iter().filter_map(|browser| {
        let name = &browser.name;
        let why = match browser.sight {
            Sight::NotAsked => format!("Embargo can’t see yet which site is open in {name}"),
            Sight::Refused => {
                format!("macOS doesn’t let Embargo see which site is open in {name}")
            }
            Sight::Allowed | Sight::CantSay => return None,
        };
        let words = format!("{why}, so all of {name} is blocked when a block has sites.");
        let button = button(window, browser, |words| parts::warning_button(look, words))?;
        Some(parts::warning(look, &words, button))
    });
    stopped
        .into_iter()
        .chain(no_notices)
        .chain(browsers)
        .collect()
}

/// The button for what a person can do about this browser, drawn with its
/// words.
pub(crate) fn button(window: &Window, browser: &Browser, draw: impl Fn(&str) -> El) -> Option<El> {
    if !browser.sight.can_be_allowed() {
        return None;
    }
    let id = browser.id.clone();
    let button = if browser.sight == Sight::NotAsked {
        let allow = draw("Allow").on_press(move |window: &mut Window| window.ask_to_allow(&id));
        // macOS asks about one browser at a time.
        parts::off_when(window.asks_person, allow)
    } else {
        draw(OPEN).on_press(move |window: &mut Window| {
            window.ask_macos(Ask::BrowserSettings(id.clone()));
        })
    };
    Some(button.key(format!("allow-{}", browser.id)))
}
