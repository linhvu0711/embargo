//! What each screen does with a press: it asks Embargo, and then it shows what
//! is true now, or why nothing was done.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use embargo_core::{Press, Reply, Request, View};
use rune::{Tx, WakeKey};

use crate::model::{Act, BlockId, Data, Level, ListId};
use crate::view::Rules;

/// The next second.
const SECOND: WakeKey = WakeKey::new(1);

/// How often a screen looks different when only the time moves on.
pub enum Ticks {
    Never,
    EachMinute,
    EachSecond,
}

impl Ticks {
    /// For a screen with the running blocks, and with a form that says when a
    /// new one would end.
    pub fn of_blocks(data: &Data) -> Self {
        if data.running.is_empty() {
            Self::EachMinute
        } else {
            Self::EachSecond
        }
    }
}

/// Does this to the block. Gives what Embargo knows after it, or the words
/// for the person.
pub fn press(rules: &dyn Rules, block: BlockId, press: Press) -> Result<View, String> {
    let block = embargo_core::BlockId(block.0);
    rules
        .ask(Request::Press { block, press })
        .map(|_| rules.view())
        .map_err(|refusal| refusal.to_string())
}

/// A screen with the cards of running blocks.
pub trait Acts: 'static {
    fn data(&self) -> &Data;
    fn data_mut(&mut self) -> &mut Data;
    /// None for a screen that only draws.
    fn rules(&self) -> Option<&dyn Rules>;
    /// Asks the person about the emergency pass, to end this block.
    fn ask_pass(&mut self, block: BlockId);
    /// Embargo did what the person pressed.
    fn pressed(&mut self, _: Press) {}

    fn ticks(&self) -> Ticks {
        Ticks::of_blocks(self.data())
    }

    /// Shows what Embargo knows now. Says if anything can look different.
    fn refresh(&mut self) -> bool {
        let Some(view) = self.rules().map(|rules| rules.view()) else {
            return false;
        };
        let before = self.data().now;
        let is_new = self.data_mut().news(view);
        let now = self.data().now;
        is_new
            || match self.ticks() {
                Ticks::Never => false,
                Ticks::EachMinute => now.minute() != before.minute(),
                Ticks::EachSecond => now != before,
            }
    }

    fn act(&mut self, block: BlockId, act: Act) {
        match act {
            Act::AskPass => self.ask_pass(block),
            Act::Pick(minutes) => {
                let mut running = self.data_mut().running.iter_mut();
                if let Some(run) = running.find(|run| run.id == block) {
                    run.pick = minutes;
                }
            }
            Act::Press(what) => {
                if let Some(rules) = self.rules() {
                    let answer = press(rules, block, what);
                    let done = answer.is_ok();
                    self.data_mut().take(Some(block), answer);
                    if done {
                        self.pressed(what);
                    }
                }
            }
        }
    }

    /// Ends every Locked block. The person pressed it for this one.
    fn use_pass(&mut self, block: BlockId) {
        if let Some(rules) = self.rules() {
            let answer = rules.use_pass().map(|()| rules.view());
            let answer = answer.map_err(|refusal| refusal.to_string());
            self.data_mut().take(Some(block), answer);
        }
    }

    /// Says whether the block runs.
    fn start(&mut self, list: ListId, minutes: u16, level: Level) -> bool {
        let Some(list) = self.data().list(list) else {
            return false;
        };
        let request = Request::Start {
            list: list.name.clone(),
            length: format!("{minutes}m"),
            level: level.name().into(),
        };
        self.ask(request).is_some()
    }

    /// For everything that is not about one running block. None when Embargo
    /// refused.
    fn ask(&mut self, request: Request) -> Option<Reply> {
        let rules = self.rules()?;
        let (answer, view) = (rules.ask(request), rules.view());
        let (reply, answer) = match answer {
            Ok(reply) => (Some(reply), Ok(view)),
            Err(refusal) => (None, Err(refusal.to_string())),
        };
        self.data_mut().take(None, answer);
        reply
    }
}

/// Looks each second, and only while someone can see the screen. Says if it
/// must be drawn again.
pub(crate) fn each_second<S: Acts>(screen: &mut S, tx: &mut Tx) -> bool {
    if !tx.window_visible() {
        return false;
    }
    tx.wake_after_key(SECOND, rest_of_second());
    screen.refresh()
}

/// How long the second that runs now still takes.
fn rest_of_second() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let part = now.unwrap_or_default().subsec_nanos();
    Duration::from_secs(1) - Duration::from_nanos(part.into())
}
