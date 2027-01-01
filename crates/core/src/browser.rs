//! When a browser as a whole is blocked, by what it says about its pages.

use core::time::Duration;

/// How long a blocked page may stay, or an answer make no sense, before the
/// whole browser is blocked.
const FAIL_LIMIT: Duration = Duration::from_secs(2);

/// What a browser said about its open pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// No blocked page is open.
    Clean,
    /// A blocked page is open.
    Blocked,
    TooSlow,
    /// The person doesn't let Embargo ask.
    Refused,
    /// The answer made no sense.
    Broken,
    /// The browser has no way to say which page is open.
    CantSay,
}

/// Why an app is blocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The app itself is on the list.
    App,
    CantSay,
    NotAllowed,
    SwapFailed,
}

/// Follows one browser and says when to block all of it.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    failing_since: Option<Duration>,
    why: Option<Why>,
}

impl Watch {
    /// `now` is the time since any fixed moment. The result holds until the
    /// next answer.
    pub fn hear(&mut self, answer: Answer, now: Duration) -> Option<Why> {
        match answer {
            Answer::TooSlow => {}
            Answer::Clean => *self = Self::default(),
            Answer::CantSay => self.why = Some(Why::CantSay),
            Answer::Refused => self.why = Some(Why::NotAllowed),
            Answer::Blocked => self.why = self.fail(now, Why::SwapFailed),
            Answer::Broken => self.why = self.fail(now, Why::CantSay),
        }
        self.why
    }

    fn fail(&mut self, now: Duration, why: Why) -> Option<Why> {
        let since = *self.failing_since.get_or_insert(now);
        (now.saturating_sub(since) >= FAIL_LIMIT).then_some(why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_a_whole_browser_only_when_its_pages_cant_be_blocked() {
        use Answer::*;
        type Row = (&'static [(Answer, f32)], Option<Why>);
        let table: [Row; 9] = [
            (&[(CantSay, 0.0)], Some(Why::CantSay)),
            (&[(Refused, 0.0)], Some(Why::NotAllowed)),
            (&[(Blocked, 0.0), (Blocked, 1.9)], None),
            (&[(Blocked, 0.0), (Blocked, 2.0)], Some(Why::SwapFailed)),
            (&[(Broken, 0.0), (Broken, 1.9)], None),
            (&[(Broken, 0.0), (Broken, 2.0)], Some(Why::CantSay)),
            (&[(Blocked, 0.0), (Clean, 1.0), (Blocked, 2.5)], None),
            (&[(TooSlow, 0.0), (TooSlow, 2.0), (TooSlow, 60.0)], None),
            (&[(Refused, 0.0), (Clean, 1.0)], None),
        ];
        for (answers, expected) in table {
            // Given
            let mut watch = Watch::default();
            // When
            let mut last = None;
            for (answer, seconds) in answers {
                last = watch.hear(*answer, Duration::from_secs_f32(*seconds));
            }
            // Then
            assert_eq!(last, expected, "{answers:?}");
        }
    }
}
