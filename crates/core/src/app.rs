//! What to do about a blocked app that stays on screen.

use core::time::Duration;

/// How long an app gets to hide before it is asked to quit.
const HIDE_LIMIT: Duration = Duration::from_secs(1);

/// What to do about a blocked app that has a window on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hide,
    AskToQuit,
    Cover,
}

/// Never a forced quit: the app can hold work the person hasn't saved.
pub fn next_step(on_screen_for: Duration, asked_to_quit: bool) -> Step {
    if asked_to_quit {
        Step::Cover
    } else if on_screen_for >= HIDE_LIMIT {
        Step::AskToQuit
    } else {
        Step::Hide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_an_app_to_quit_only_after_it_stayed_on_screen() {
        // Given
        let table = [
            (0, false, Step::Hide),
            (900, false, Step::Hide),
            (1000, false, Step::AskToQuit),
            (1200, true, Step::Cover),
            (60_000, true, Step::Cover),
        ];
        for (millis, asked, expected) in table {
            // When
            let step = next_step(Duration::from_millis(millis), asked);
            // Then
            assert_eq!(step, expected, "{millis} ms, asked: {asked}");
        }
    }
}
