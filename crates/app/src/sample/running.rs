//! A clock and a block that runs, as the prototype has them, until #6.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::model::{Act, Asked, BlockId, Data, Level, Running, ScheduledId, Span, Step};
use crate::sample::lists;
use crate::time::{Moment, TimeOfDay};

/// Wednesday 30 December 2026.
const TODAY: i64 = 20_817;
const START: Moment = Moment(Moment::new(TODAY, TimeOfDay(14 * 60 + 36)).0 + 12);

/// In seconds.
const TO_CHOOSE: i64 = 2 * 60;
const FIRST_WAIT: i64 = 30;
const LONGEST_WAIT: i64 = 8 * 60;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

pub fn start(data: &mut Data) {
    let today = |hour: u16| Moment::new(TODAY, TimeOfDay(hour * 60));
    data.now = START;
    data.pass = true;
    data.next_pass = Moment::new(TODAY + 7, TimeOfDay(0));
    data.running = vec![Running {
        id: BlockId(1),
        name: "Afternoon focus".into(),
        list: lists::SOCIAL,
        scheduled: Some(ScheduledId(2)),
        level: Level::Hard,
        start: today(13),
        end: today(17),
        pick: 5,
        wait: FIRST_WAIT,
        step: Step::Running,
        on_break: None,
    }];
}

/// How long the second that runs now still takes.
pub fn rest_of_second() -> Duration {
    Duration::from_secs(1) - Duration::from_nanos(STARTED.elapsed().subsec_nanos().into())
}

/// Moves everything to this second. Says if anything changed.
pub fn tick(data: &mut Data) -> bool {
    let now = START + STARTED.elapsed().as_secs() as i64;
    if now == data.now {
        return false;
    }
    data.now = now;
    data.running.retain(|block| now < block.end);
    for block in &mut data.running {
        if let Step::Waiting(asked, Span { until, .. }) = block.step
            && now >= until
        {
            let span = Span {
                from: until,
                until: until + TO_CHOOSE,
            };
            block.step = Step::Ready(asked, span);
        }
        if matches!(block.step, Step::Ready(_, span) if now >= span.until) {
            block.step = Step::Running;
        }
        if block.on_break.is_some_and(|span| now >= span.until) {
            block.on_break = None;
        }
    }
    true
}

pub fn act(data: &mut Data, id: BlockId, act: Act) {
    let now = data.now;
    let Some(block) = data.running.iter_mut().find(|block| block.id == id) else {
        return;
    };
    match act {
        Act::Pick(minutes) => block.pick = minutes,
        Act::Ask(Asked::Break) if block.level == Level::Easy => take_break(block, now),
        Act::Ask(Asked::Stop) if block.level == Level::Easy => drop(data, id),
        Act::Ask(asked) => {
            let span = Span {
                from: now,
                until: now + block.wait,
            };
            block.step = Step::Waiting(asked, span);
        }
        Act::Keep => block.step = Step::Running,
        Act::TakeBreak => take_break(block, now),
        Act::EndBreak => block.on_break = None,
        Act::Stop => drop(data, id),
    }
}

fn take_break(block: &mut Running, now: Moment) {
    let end = now + i64::from(block.pick) * 60;
    let until = if end < block.end { end } else { block.end };
    block.step = Step::Running;
    block.on_break = Some(Span { from: now, until });
    block.wait = (block.wait * 2).min(LONGEST_WAIT);
}

fn drop(data: &mut Data, id: BlockId) {
    data.running.retain(|block| block.id != id);
}
