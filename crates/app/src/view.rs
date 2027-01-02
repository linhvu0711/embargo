//! What the window asks of Embargo, and how the answer becomes what the
//! screens draw.

use embargo_core::{
    BreakLength, ListHold, PASS_AGAIN, Refusal, Reply, Request, Stage, View, When, Wish,
};

use crate::model::{App, Asked, Data, Item, List, Running, Scheduled, Span, Step};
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
        self.next = view.next.map(|(id, at)| (id, moment(at)));
        for app in view.lists.iter().flat_map(|list| &list.apps) {
            if self.apps.iter().all(|known| known.id != app.id) {
                self.apps.push(App {
                    id: app.id.clone(),
                    name: app.name.clone(),
                    here: false,
                });
            }
        }
        self.lists = view
            .lists
            .into_iter()
            .map(|one| {
                let hold = hold_on(&view.held_lists, one.id);
                list(one, hold)
            })
            .collect();
        let scheduled = view.scheduled.into_iter().map(|block| Scheduled {
            hold: hold_on(&view.held_scheduled, block.id),
            id: block.id,
            name: block.name,
            list: block.list_id,
            days: block.days,
            hours: block.hours,
            level: block.level,
            on: block.on,
            next: block.next.map(moment),
        });
        self.scheduled = scheduled.collect();
        let old = std::mem::take(&mut self.running);
        // The newest is the first.
        let running = view.running.into_iter().rev().map(|block| {
            let id = block.id;
            let old = old.iter().find(|run| run.id == id);
            let pick = old.map_or(BreakLength::SHORTEST, |run| run.pick);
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
                list: block.list,
                scheduled: block.scheduled,
                level: block.level,
                start: moment(block.started),
                end: moment(block.until),
                pick,
                wait: block.wait,
                step,
                on_break: block
                    .break_from
                    .zip(block.break_until)
                    .map(|(from, until)| span(from, until)),
                refused: old.and_then(|run| run.refused.clone()),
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

fn hold_on<Id: PartialEq, Hold: Clone>(holds: &[(Id, Hold)], id: Id) -> Option<Hold> {
    let (_, hold) = holds.iter().find(|(held, _)| *held == id)?;
    Some(hold.clone())
}

fn list(list: embargo_core::List, hold: Option<ListHold>) -> List {
    let apps = list.apps.into_iter().map(|app| Item::App(app.id));
    let sites = list.sites.iter().map(|site| Item::Site(site.to_string()));
    List {
        id: list.id,
        name: list.name,
        items: apps.chain(sites).collect(),
        hold,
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
