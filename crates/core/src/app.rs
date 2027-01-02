//! What to do about the blocked apps that run.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::time::Duration;

use crate::browser::Why;

/// How long an app gets to hide before it is asked to quit.
const HIDE_LIMIT: Duration = Duration::from_secs(1);

/// What must happen with a running app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Free,
    /// Hide it with no block screen, so that macOS's question stays in view.
    WhileAsking,
    Blocked(Why),
}

/// A running app, as the Mac has it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its process ID.
    pub pid: i32,
    pub hold: Hold,
    /// It has a window there. An app that refuses to hide still says it is
    /// hidden, so only this tells whether it is gone.
    pub on_screen: bool,
    /// What the app itself says.
    pub is_hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hide,
    /// Never a forced quit: the app can hold work the person hasn't saved.
    AskToQuit,
}

/// The block screen. One screen covers all the apps that stay, under the name
/// of the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    /// The app it names.
    pub pid: i32,
    pub why: Why,
    /// Counts the hidings, so an app that was opened again gets the screen
    /// again, also after the person closed it.
    pub time: u64,
    /// The apps to cover. None when the app is gone from the screen.
    pub covers: Vec<i32>,
}

/// What to do now, in this order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Round {
    /// Browsers to show again, which were hidden while macOS asked about them.
    pub back: Vec<i32>,
    pub steps: Vec<(i32, Step)>,
    pub screen: Option<Screen>,
}

/// Follows each app that must go, until it quits or is free.
#[derive(Clone, Debug, Default)]
pub struct Hiding {
    apps: BTreeMap<i32, Followed>,
    times: u64,
    /// For the app that was hidden last.
    last: Option<Screen>,
}

/// What one app has done so far.
#[derive(Clone, Debug)]
struct Followed {
    was_hidden: bool,
    /// Hidden only until the person answers macOS's question.
    is_asking: bool,
    on_screen_since: Option<Duration>,
    asked_to_quit: bool,
    /// Its windows are gone, and the block screen told the person why.
    told: Option<Why>,
}

impl Hiding {
    /// `found` holds every app that must go, and the browsers that are free.
    /// `now` is the time since any fixed moment.
    pub fn hear(&mut self, found: &[Found], now: Duration) -> Round {
        self.apps
            .retain(|pid, _| found.iter().any(|one| one.pid == *pid));
        let mut round = Round::default();
        for one in found {
            let why = match one.hold {
                Hold::Free => {
                    let app = self.apps.remove(&one.pid);
                    if app.is_some_and(|app| app.is_asking) {
                        round.back.push(one.pid);
                    }
                    continue;
                }
                Hold::WhileAsking => None,
                Hold::Blocked(why) => Some(why),
            };
            let app = self.apps.entry(one.pid).or_insert(Followed {
                was_hidden: true,
                is_asking: false,
                on_screen_since: None,
                asked_to_quit: false,
                told: why,
            });
            app.is_asking = why.is_none();
            if one.on_screen || (!one.is_hidden && app.was_hidden) {
                app.told = None;
            }
            app.was_hidden = one.is_hidden;
            if one.on_screen || !one.is_hidden {
                round.steps.push((one.pid, Step::Hide));
            }
            let screen = |why, time| Screen {
                pid: one.pid,
                why,
                time,
                covers: Vec::new(),
            };
            if one.on_screen {
                let since = *app.on_screen_since.get_or_insert(now);
                let Some(why) = why else { continue };
                if app.asked_to_quit {
                    let all = round.screen.get_or_insert(screen(why, self.times));
                    all.covers.push(one.pid);
                } else if now.saturating_sub(since) >= HIDE_LIMIT {
                    app.asked_to_quit = true;
                    round.steps.push((one.pid, Step::AskToQuit));
                }
                continue;
            }
            app.on_screen_since = None;
            app.asked_to_quit = false;
            if app.told != why {
                app.told = why;
                if let Some(why) = why {
                    self.times += 1;
                    self.last = Some(screen(why, self.times));
                }
            }
        }
        self.last.take_if(|last| !self.apps.contains_key(&last.pid));
        if round.screen.is_none() {
            round.screen = self.last.clone();
        }
        round
    }

    /// An app still has to go, or macOS still asks about one.
    pub fn is_busy(&self) -> bool {
        let busy = |app: &Followed| app.is_asking || app.on_screen_since.is_some();
        self.apps.values().any(busy)
    }

    /// No app must go.
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    fn found(pid: i32, hold: Hold, on_screen: bool) -> Found {
        Found {
            pid,
            hold,
            on_screen,
            is_hidden: !on_screen,
        }
    }

    fn screen(pid: i32, time: u64, covers: &[i32]) -> Option<Screen> {
        Some(Screen {
            pid,
            why: Why::App,
            time,
            covers: covers.to_vec(),
        })
    }

    #[test]
    fn covers_an_app_that_will_not_hide() {
        use Step::{AskToQuit, Hide};
        // Given
        let app = |pid, on_screen| found(pid, Hold::Blocked(Why::App), on_screen);
        let one = vec![(1, Hide)];
        let both = vec![(1, Hide), (2, Hide)];
        let table = [
            (0, vec![app(1, true), app(2, true)], both.clone(), None),
            (
                150,
                vec![app(1, true), app(2, false)],
                one,
                screen(2, 1, &[]),
            ),
            (
                1000,
                vec![app(1, true), app(2, false)],
                vec![(1, Hide), (1, AskToQuit)],
                screen(2, 1, &[]),
            ),
            (
                1150,
                vec![app(1, true), app(2, true)],
                both.clone(),
                screen(1, 1, &[1]),
            ),
            (
                2150,
                vec![app(1, true), app(2, true)],
                vec![(1, Hide), (2, Hide), (2, AskToQuit)],
                screen(1, 1, &[1]),
            ),
            (
                2300,
                vec![app(1, true), app(2, true)],
                both,
                screen(1, 1, &[1, 2]),
            ),
            (
                2450,
                vec![app(1, false), app(2, false)],
                vec![],
                screen(2, 3, &[]),
            ),
            (2600, vec![app(1, false)], vec![], None),
        ];
        let mut hiding = Hiding::default();
        for (millis, found, steps, screen) in table {
            // When
            let round = hiding.hear(&found, Duration::from_millis(millis));
            // Then
            let back = vec![];
            assert_eq!(
                round,
                Round {
                    back,
                    steps,
                    screen
                },
                "{millis} ms"
            );
        }
    }

    #[test]
    fn brings_a_browser_back_after_macos_asked_about_it() {
        // Given
        let mut hiding = Hiding::default();
        let asking = |on_screen| [found(7, Hold::WhileAsking, on_screen)];
        // When
        let rounds = [(0, true), (1500, true), (1600, false)].map(|(millis, on_screen)| {
            hiding.hear(&asking(on_screen), Duration::from_millis(millis))
        });
        let now = Duration::from_millis(1700);
        let free = hiding.clone().hear(&[found(7, Hold::Free, false)], now);
        let blocked = hiding.hear(&[found(7, Hold::Blocked(Why::App), false)], now);
        // Then
        let hide = Round {
            steps: vec![(7, Step::Hide)],
            ..Round::default()
        };
        assert_eq!(rounds, [hide.clone(), hide, Round::default()]);
        let back = Round {
            back: vec![7],
            ..Round::default()
        };
        assert_eq!(free, back);
        let screen = screen(7, 1, &[]);
        assert_eq!(
            blocked,
            Round {
                screen,
                ..Round::default()
            }
        );
    }
}
