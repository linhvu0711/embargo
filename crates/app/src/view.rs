//! What the window asks of Embargo, and how the answer becomes what the
//! screens draw.

use embargo_core::{Level as CoreLevel, Refusal, Reply, Request, View, When};

use crate::model::{
    App, BlockId, Data, Item, Level, List, ListId, Running, Scheduled, ScheduledId, Span, Step,
};
use crate::time::{Moment, TimeOfDay};

/// The engine, for a window on a computer where it runs.
pub trait Rules {
    fn ask(&self, request: Request) -> Result<Reply, Refusal>;
    fn view(&self) -> View;
}

/// In seconds.
const FIRST_WAIT: i64 = 30;

impl Data {
    /// Takes over what Embargo knows now. What only the window knows stays.
    pub fn show(&mut self, view: View) {
        let moment = |when: When| {
            let minute = Moment::new(view.today + when.days_ahead, when.time);
            minute + when.at.0.rem_euclid(60)
        };
        self.now = moment(view.now);
        self.next = view.next.map(|(id, at)| (ScheduledId(id.0), moment(at)));
        for app in view.lists.iter().flat_map(|list| &list.apps) {
            if self.apps.iter().all(|known| known.id != app.id) {
                self.apps.push(App {
                    id: app.id.clone(),
                    name: app.name.clone(),
                    icon: None,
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
            Running {
                id,
                name: block.name,
                list: ListId(block.list.0),
                scheduled: block.scheduled.map(|id| ScheduledId(id.0)),
                level: block.level.into(),
                start: moment(block.started),
                end: moment(block.until),
                pick: pick.map_or(5, |(_, pick)| *pick),
                // The waits come from the engine with #6. Until #6 no card
                // shows one.
                wait: FIRST_WAIT,
                step: Step::Running,
                on_break: block.break_until.map(|until| Span {
                    from: self.now,
                    until: moment(until),
                }),
            }
        });
        self.running = running.collect();
        // Nobody can use the pass until #6.
        self.pass = true;
        self.next_pass = Moment::new(view.today + 7, TimeOfDay::at_minute(0));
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
