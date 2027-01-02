//! What the window asks of Embargo, and how the answer becomes what the
//! screens draw.

use embargo_core::{
    BreakLength, Level as CoreLevel, PASS_AGAIN, Refusal, Reply, Request, Stage, View, When, Wish,
};

use crate::model::{
    App, Asked, BlockId, Data, Item, Level, List, ListId, Running, Scheduled, ScheduledId, Span,
    Step,
};
use crate::time::Moment;

/// The engine, for a window on a computer where it runs.
pub trait Rules {
    fn ask(&self, request: Request) -> Result<Reply, Refusal>;
    fn view(&self) -> View;
    /// Ends every Locked block. Only a screen of the app can ask for it.
    fn use_pass(&self) -> Result<(), Refusal>;
}

/// The last view, without the time of day.
#[derive(Default)]
pub struct Seen(Option<View>);

impl Seen {
    /// Says if more than the time changed since the last one, and keeps this
    /// one.
    pub fn is_new(&mut self, view: &View) -> bool {
        let view = Some(view.without_time());
        let is_new = self.0 != view;
        self.0 = view;
        is_new
    }
}

impl Data {
    /// Shows the view, and says if more than the time changed since the last
    /// one.
    pub fn news(&mut self, view: View) -> bool {
        let is_new = self.seen.is_new(&view);
        self.show(view);
        is_new
    }

    /// Takes over what Embargo knows now. What only the screen knows stays.
    pub fn show(&mut self, view: View) {
        let moment = |when: When| Moment::real(when, view.today);
        let span = |from, until| Span {
            from: moment(from),
            until: moment(until),
        };
        self.now = moment(view.now);
        self.next = view.next.map(|(id, at)| (ScheduledId(id.0), moment(at)));
        for app in view.lists.iter().flat_map(|list| &list.apps) {
            if self.apps.iter().all(|known| known.id != app.id) {
                self.apps.push(App {
                    id: app.id.clone(),
                    name: app.name.clone(),
                    here: false,
                });
            }
        }
        self.lists = view.lists.into_iter().map(list).collect();
        let scheduled = view.scheduled.into_iter().map(|block| Scheduled {
            id: ScheduledId(block.id.0),
            name: block.name,
            list: ListId(block.list_id.0),
            days: block.days.from_monday(),
            start: block.hours.start,
            end: block.hours.end,
            level: block.level.into(),
            on: block.on,
            next: block.next.map(moment),
        });
        self.scheduled = scheduled.collect();
        let picks: Vec<_> = self.running.iter().map(|run| (run.id, run.pick)).collect();
        // The newest is the first.
        let running = view.running.into_iter().rev().map(|block| {
            let id = BlockId(block.id.0);
            let pick = picks.iter().find(|(known, _)| *known == id);
            let pick = pick.map_or(BreakLength::SHORTEST, |(_, pick)| *pick);
            let (pick, step) = match block.stage {
                Stage::Running => (pick, Step::Running),
                Stage::Waiting { wish, from, until } => {
                    let (pick, asked) = asked(wish, pick);
                    (pick, Step::Waiting(asked, span(from, until)))
                }
                Stage::Ready { wish, from, until } => {
                    let (pick, asked) = asked(wish, pick);
                    (pick, Step::Ready(asked, span(from, until)))
                }
            };
            Running {
                id,
                name: block.name,
                list: ListId(block.list.0),
                scheduled: block.scheduled.map(|id| ScheduledId(id.0)),
                level: block.level.into(),
                start: moment(block.started),
                end: moment(block.until),
                pick,
                wait: block.wait,
                step,
                on_break: block
                    .break_from
                    .zip(block.break_until)
                    .map(|(from, until)| span(from, until)),
            }
        });
        self.running = running.collect();
        self.pass = view.next_pass.is_none();
        self.next_pass = view.next_pass.map_or(self.now + PASS_AGAIN, moment);
        self.quit_after = view.quit_after.map(moment);
        self.appearance = view.appearance;
        self.come_back = view.come_back;
        self.first_run = view.first_run;
    }
}

/// The break that waits has the length the person asked for, also when that
/// was on another screen.
fn asked(wish: Wish, pick: u32) -> (u32, Asked) {
    match wish {
        Wish::Break(length) => (length.minutes(), Asked::Break),
        Wish::Stop => (pick, Asked::Stop),
    }
}

fn list(list: embargo_core::List) -> List {
    let apps = list.apps.into_iter().map(|app| Item::App(app.id));
    let sites = list.sites.iter().map(|site| Item::Site(site.to_string()));
    List {
        id: ListId(list.id.0),
        name: list.name,
        items: apps.chain(sites).collect(),
    }
}

impl From<CoreLevel> for Level {
    fn from(level: CoreLevel) -> Self {
        match level {
            CoreLevel::Easy => Self::Easy,
            CoreLevel::Hard => Self::Hard,
            CoreLevel::Locked => Self::Locked,
        }
    }
}

impl From<Level> for CoreLevel {
    fn from(level: Level) -> Self {
        match level {
            Level::Easy => Self::Easy,
            Level::Hard => Self::Hard,
            Level::Locked => Self::Locked,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use embargo_core::{State, Timestamp};

    use super::*;
    use crate::lists::tests::TestMac;

    const NOW: Timestamp = Timestamp(1_805_673_600);

    /// Embargo's own rules, at a time that stands still.
    #[derive(Clone, Default)]
    pub(crate) struct TestRules(Rc<RefCell<State>>);

    impl Rules for TestRules {
        fn ask(&self, request: Request) -> Result<Reply, Refusal> {
            self.0.borrow_mut().answer(request, NOW, &TestMac)
        }

        fn view(&self) -> View {
            self.0.borrow().view(NOW, &TestMac)
        }

        fn use_pass(&self) -> Result<(), Refusal> {
            unreachable!("no test uses the pass")
        }
    }
}
