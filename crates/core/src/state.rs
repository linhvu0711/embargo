//! All that Embargo knows, and the one place where it changes.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::block::{Answer, Block, BreakLength, Source, Wish};
use crate::list::{never_blocked, same};
use crate::scheduled::ScheduledBlock;
use crate::time::day_of;
use crate::{
    App, Appearance, BlockId, Choice, Days, Edits, FirstRun, FirstStep, Held, Hours, Length, Level,
    List, ListHold, ListId, Mac, Made, Next, Notice, Press, Refusal, Reply, Request, Running,
    Scheduled, ScheduledHold, ScheduledId, Site, Status, Timestamp, View, When,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    setup: Setup,
    here: Here,
}

/// What the person set up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Setup {
    /// Every ID comes from this one counter, so none is used twice.
    last_id: u64,
    lists: Vec<List>,
    scheduled: Vec<ScheduledBlock>,
}

/// What is true on this Mac alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Here {
    blocks: Vec<Block>,
    stopped: Vec<Stopped>,
    /// When the emergency pass was last used.
    pass_used: Option<Timestamp>,
    appearance: Appearance,
    #[serde(default = "yes")]
    come_back: bool,
    #[serde(default)]
    first_run: FirstRun,
}

fn yes() -> bool {
    true
}

impl Default for Here {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            stopped: Vec::new(),
            pass_used: None,
            appearance: Appearance::default(),
            come_back: yes(),
            first_run: FirstRun::default(),
        }
    }
}

/// How long after the emergency pass the next one comes, in seconds.
pub const PASS_AGAIN: i64 = 7 * 24 * 60 * 60;

/// How long before a scheduled block starts the person hears of it, in seconds.
const BEFORE_START: i64 = 5 * 60;
/// The same for the end of a break.
const BEFORE_BREAK_END: i64 = 60;

/// A scheduled block that the person stopped. It doesn't start again before
/// these hours are over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Stopped {
    id: ScheduledId,
    until: Timestamp,
}

impl State {
    /// A refused request changes nothing.
    pub fn answer(
        &mut self,
        request: Request,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Reply, Refusal> {
        let mut next = self.clone();
        next.tick(now, mac);
        let reply = next.carry_out(request, now, mac)?;
        *self = next;
        Ok(reply)
    }

    /// The emergency pass: ends every Locked block. It is no `Request`, so the
    /// command can't send it.
    pub fn use_pass(&mut self, now: Timestamp, mac: &dyn Mac) -> Result<(), Refusal> {
        self.tick(now, mac);
        if let Some(again) = self.next_pass(now) {
            return Err(Refusal::PassUsed {
                again: When::new(again, now, mac),
            });
        }
        let locked = |state: &Self| {
            let is_locked = |block| state.setup.level_of(block) == Level::Locked;
            state.here.blocks.iter().position(is_locked)
        };
        if locked(self).is_none() {
            return Err(Refusal::NoLocked);
        }
        while let Some(place) = locked(self) {
            self.end_early(place);
        }
        self.here.pass_used = Some(now);
        Ok(())
    }

    /// When the next pass comes, once this one is used.
    fn next_pass(&self, now: Timestamp) -> Option<Timestamp> {
        let again = self.here.pass_used.map(|used| used.after(PASS_AGAIN));
        again.filter(|again| now < *again)
    }

    /// Does what time alone brings. Called often, and it catches up after
    /// any gap.
    pub fn tick(&mut self, now: Timestamp, mac: &dyn Mac) {
        self.here.blocks.retain(|block| now < block.ends);
        for block in &mut self.here.blocks {
            block.tick(now);
        }
        self.here.stopped.retain(|stopped| now < stopped.until);
        self.start_due(now, mac);
    }

    /// Starts each scheduled block that is in its hours.
    fn start_due(&mut self, now: Timestamp, mac: &dyn Mac) {
        for scheduled in &self.setup.scheduled {
            let id = scheduled.id;
            let runs = self.here.blocks.iter().any(|block| block.is_from(id));
            let stopped = self.here.stopped.iter().any(|stopped| stopped.id == id);
            if runs || stopped {
                continue;
            }
            if let Some((starts, ends)) = scheduled.run(now, mac) {
                self.setup.last_id += 1;
                let number = BlockId(self.setup.last_id);
                self.here
                    .blocks
                    .push(Block::new(number, Source::Scheduled(id), starts, ends));
            }
        }
    }

    /// Whether Embargo opens again after a force-quit.
    pub fn comes_back(&self) -> bool {
        self.here.come_back
    }

    /// What the running blocks together hold. One on a break holds nothing.
    pub fn held(&self) -> Held {
        let mut held = Held::default();
        for block in &self.here.blocks {
            if block.rest.is_some() {
                continue;
            }
            let list = self.setup.list_of(block).held();
            held.apps.extend(list.apps);
            held.sites.extend(list.sites);
        }
        drop_repeats(&mut held.apps, String::eq);
        drop_repeats(&mut held.sites, String::eq);
        held
    }

    pub fn view(&self, now: Timestamp, mac: &dyn Mac) -> View {
        let when = |at| When::new(at, now, mac);
        View {
            now: when(now),
            today: day_of(now, mac),
            lists: self.setup.lists.clone(),
            scheduled: self.show_all_scheduled(now, mac),
            running: self.show_running(now, mac),
            next: self
                .next(now, mac)
                .map(|(next, starts)| (next.id, when(starts))),
            next_pass: self.next_pass(now).map(when),
            quit_after: last_of(self.strict(|_| true)).map(|block| when(block.ends)),
            held_lists: self.held_lists(now, mac),
            held_scheduled: self.held_scheduled(now, mac),
            appearance: self.here.appearance,
            come_back: self.here.come_back,
            first_run: self.first_run(),
        }
    }

    fn first_run(&self) -> Option<FirstRun> {
        let first = &self.here.first_run;
        // The lists of a person who had Embargo before it had a first run.
        let had_lists = *first == FirstRun::default() && !self.setup.lists.is_empty();
        (first.step != FirstStep::Done && !had_lists).then(|| first.clone())
    }

    fn show_running(&self, now: Timestamp, mac: &dyn Mac) -> Vec<Running> {
        let show = |block| self.setup.show(block, now, mac);
        self.here.blocks.iter().map(show).collect()
    }

    fn show_all_scheduled(&self, now: Timestamp, mac: &dyn Mac) -> Vec<Scheduled> {
        let show = |scheduled| self.setup.show_scheduled(scheduled, now, mac);
        self.setup.scheduled.iter().map(show).collect()
    }

    /// When the last running block ends. One on a break still runs.
    pub fn runs_until(&self, now: Timestamp, mac: &dyn Mac) -> Option<When> {
        let last = self.here.blocks.iter().map(|block| block.ends).max()?;
        Some(When::new(last, now, mac))
    }

    /// Whether everything that a block names is there. Only a file that
    /// Embargo didn't write can fail this.
    pub fn is_sound(&self) -> bool {
        let has_list = |id| self.setup.lists.iter().any(|list| list.id == id);
        let has_scheduled = |id| self.setup.scheduled.iter().any(|block| block.id == id);
        self.setup
            .scheduled
            .iter()
            .all(|scheduled| has_list(scheduled.list))
            && self.here.blocks.iter().all(|block| match block.of {
                Source::Instant { list, .. } => has_list(list),
                Source::Scheduled(id) => has_scheduled(id),
            })
    }

    /// Keeps what Terminal changed since the person was here last.
    fn put_first_list(
        &mut self,
        choice: &Choice,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<List, Refusal> {
        let made = self.here.first_run.made.as_ref();
        let made = made.and_then(|made| {
            let list = self.setup.lists.iter().find(|list| list.id == made.list)?;
            Some((list, Edits::between(&made.choice, choice)))
        });
        let Some((list, mut edits)) = made else {
            return self.make_list(&choice.name, &choice.apps, &choice.sites, mac);
        };
        let on_list = |id: &String| list.apps.iter().any(|app| app.id == *id);
        edits.remove_apps.retain(on_list);
        let on_list = |one: &String| list.sites.iter().any(|site| site.as_str() == one);
        edits.remove_sites.retain(on_list);
        self.change_list(list.id, edits, now, mac)
    }

    fn make_list(
        &mut self,
        name: &str,
        apps: &[String],
        sites: &[String],
        mac: &dyn Mac,
    ) -> Result<List, Refusal> {
        let list = List {
            id: ListId(self.setup.new_id()),
            name: name.into(),
            apps: find_apps(apps, mac)?,
            sites: read_sites(sites)?,
        };
        self.setup.put_list(list)
    }

    fn change_list(
        &mut self,
        id: ListId,
        edits: Edits,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<List, Refusal> {
        let mut list = self.setup.list_by_id(id).clone();
        if !(edits.remove_apps.is_empty() && edits.remove_sites.is_empty()) {
            self.refuse_looser(self.holders(id), now, mac)?;
        }
        // Looked up on the list itself, so an app that left the Mac can still
        // go.
        for text in &edits.remove_apps {
            let text = text.trim();
            remove(&mut list.apps, |app| app.is(text)).ok_or_else(|| Refusal::NotOnList {
                item: text.into(),
                list: list.name.clone(),
            })?;
        }
        for site in read_sites(&edits.remove_sites)? {
            remove(&mut list.sites, |one| *one == site).ok_or_else(|| Refusal::NotOnList {
                item: site.as_str().into(),
                list: list.name.clone(),
            })?;
        }
        list.apps.extend(find_apps(&edits.add_apps, mac)?);
        list.sites.extend(read_sites(&edits.add_sites)?);
        list.name = edits.name.unwrap_or(list.name);
        self.setup.put_list(list)
    }

    fn carry_out(
        &mut self,
        request: Request,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Reply, Refusal> {
        match request {
            Request::Lists => Ok(Reply::Lists(self.setup.lists.clone())),
            Request::ShowList { list } => Ok(Reply::List(self.setup.list(&list)?.clone())),
            Request::NewList { name, apps, sites } => {
                self.make_list(&name, &apps, &sites, mac).map(Reply::List)
            }
            Request::ChangeList {
                list,
                name,
                add_apps,
                add_sites,
                remove_apps,
                remove_sites,
            } => {
                let id = self.setup.list(&list)?.id;
                let edits = Edits {
                    name,
                    add_apps,
                    add_sites,
                    remove_apps,
                    remove_sites,
                };
                self.change_list(id, edits, now, mac).map(Reply::List)
            }
            Request::DeleteList { list } => {
                let List { id, name, .. } = self.setup.list(&list)?.clone();
                self.refuse_looser(self.holders(id), now, mac)?;
                let users = self.setup.scheduled.iter();
                let by: Vec<String> = users
                    .filter(|scheduled| scheduled.list == id)
                    .map(|scheduled| scheduled.name.clone())
                    .collect();
                if !by.is_empty() {
                    return Err(Refusal::ListInUse { list: name, by });
                }
                let setup = &self.setup;
                self.here
                    .blocks
                    .retain(|block| setup.list_of(block).id != id);
                self.setup.lists.retain(|list| list.id != id);
                Ok(Reply::Deleted(name))
            }
            Request::Status => Ok(Reply::Status(Status {
                running: self.show_running(now, mac),
                next: self.next(now, mac).map(|(next, starts)| Next {
                    name: next.name.clone(),
                    starts: When::new(starts, now, mac),
                }),
                damaged: None,
            })),
            Request::Start {
                list,
                length,
                level,
            } => {
                let list = self.setup.list(&list)?.id;
                let length: Length = length.parse()?;
                let level = level.parse()?;
                let block = Block::new(
                    BlockId(self.setup.new_id()),
                    Source::Instant { list, level },
                    now,
                    now.after(length.seconds()),
                );
                let shown = self.setup.show(&block, now, mac);
                self.here.blocks.push(block);
                Ok(Reply::Started(shown))
            }
            Request::Break { minutes, block } => {
                let place = self.place_of(block.as_deref())?;
                self.press(Press::Break(minutes), place, now, mac)
            }
            Request::EndBreak { block } => {
                let place = self.place_of(block.as_deref())?;
                self.press(Press::EndBreak, place, now, mac)
            }
            Request::Stop { block } => {
                let place = self.place_of(block.as_deref())?;
                self.press(Press::Stop, place, now, mac)
            }
            Request::Press { block, press } => {
                let mut blocks = self.here.blocks.iter();
                let place = blocks
                    .position(|one| one.id == block)
                    .ok_or_else(|| Refusal::NoSuchBlock(block.to_string()))?;
                self.press(press, place, now, mac)
            }
            Request::Appearance(appearance) => {
                self.here.appearance = appearance;
                Ok(Reply::Done)
            }
            Request::ComeBack(on) => {
                if !on {
                    self.refuse_looser(self.strict(|_| true), now, mac)?;
                }
                self.here.come_back = on;
                Ok(Reply::Done)
            }
            Request::KeepFirstRun {
                name,
                left_out,
                added_apps,
                added_sites,
            } => {
                self.here.first_run.name = name;
                self.here.first_run.left_out = left_out;
                self.here.first_run.added_apps = added_apps;
                self.here.first_run.added_sites = added_sites;
                Ok(Reply::Done)
            }
            Request::FirstList(choice) => {
                let list = self.put_first_list(&choice, now, mac)?;
                self.here.first_run.made = Some(Made {
                    list: list.id,
                    choice,
                });
                self.here.first_run.step = FirstStep::Browsers;
                Ok(Reply::List(list))
            }
            Request::FirstStep(step) => {
                self.here.first_run.step = step;
                Ok(Reply::Done)
            }
            Request::ScheduledBlocks => {
                Ok(Reply::ScheduledBlocks(self.show_all_scheduled(now, mac)))
            }
            Request::ShowScheduled { block } => {
                let scheduled = self.setup.scheduled(&block)?;
                let shown = self.setup.show_scheduled(scheduled, now, mac);
                Ok(Reply::ScheduledBlock(shown))
            }
            Request::NewScheduled {
                name,
                list,
                days,
                start,
                end,
                level,
            } => {
                let scheduled = ScheduledBlock {
                    id: ScheduledId(self.setup.new_id()),
                    name,
                    list: self.setup.list(&list)?.id,
                    days: days.as_deref().unwrap_or_default().parse()?,
                    hours: Hours::new(start.parse()?, end.parse()?)?,
                    level: level.parse()?,
                    on: true,
                };
                self.put_scheduled(scheduled, now, mac)
            }
            Request::ChangeScheduled {
                block,
                name,
                list,
                days,
                start,
                end,
                level,
            } => {
                let mut scheduled = self.setup.scheduled(&block)?.clone();
                if let Some(name) = name {
                    scheduled.name = name;
                }
                if let Some(list) = list {
                    scheduled.list = self.setup.list(&list)?.id;
                }
                if let Some(days) = days {
                    scheduled.days = days.parse::<Days>()?;
                }
                let Hours {
                    start: from,
                    end: to,
                } = scheduled.hours;
                scheduled.hours = Hours::new(
                    start.map_or(Ok(from), |start| start.parse())?,
                    end.map_or(Ok(to), |end| end.parse())?,
                )?;
                if let Some(level) = level {
                    scheduled.level = level.parse()?;
                }
                self.put_scheduled(scheduled, now, mac)
            }
            Request::SwitchScheduled { block, on } => {
                let mut scheduled = self.setup.scheduled(&block)?.clone();
                scheduled.on = on;
                // Switching it on also takes back an early stop.
                self.here.stopped.retain(|one| one.id != scheduled.id);
                self.put_scheduled(scheduled, now, mac)
            }
            Request::DeleteScheduled { block } => {
                let ScheduledBlock { id, name, .. } = self.setup.scheduled(&block)?.clone();
                self.refuse_looser(self.holder(id).into_iter(), now, mac)?;
                self.setup.scheduled.retain(|one| one.id != id);
                self.here.blocks.retain(|block| !block.is_from(id));
                self.here.stopped.retain(|one| one.id != id);
                Ok(Reply::Deleted(name))
            }
        }
    }
}

impl State {
    /// The running block a person means: by its name in any case, else by
    /// its number, or the only one when they said nothing.
    fn place_of(&self, text: Option<&str>) -> Result<usize, Refusal> {
        let blocks = &self.here.blocks;
        if blocks.is_empty() {
            return Err(Refusal::NothingRuns);
        }
        let text = text.map(str::trim);
        let places = |is: &dyn Fn(&Block) -> bool| -> Vec<usize> {
            (0..blocks.len())
                .filter(|place| is(&blocks[*place]))
                .collect()
        };
        let mut meant =
            places(&|block| text.is_none_or(|text| same(self.setup.name_of(block), text)));
        if meant.is_empty() {
            let number = text.and_then(|text| text.parse::<u64>().ok());
            meant = places(&|block| number == Some(block.id.0));
        }
        match meant[..] {
            [] => Err(Refusal::NoSuchBlock(text.unwrap_or_default().into())),
            [place] => Ok(place),
            _ => Err(Refusal::WhichBlock(
                meant
                    .into_iter()
                    .map(|place| (blocks[place].id, self.name_at(place)))
                    .collect(),
            )),
        }
    }

    fn name_at(&self, place: usize) -> String {
        self.setup.name_of(&self.here.blocks[place]).into()
    }

    /// Those of these that run on Hard or Locked.
    fn strict(&self, is: impl Fn(&Block) -> bool) -> impl Iterator<Item = &Block> {
        let blocks = self.here.blocks.iter();
        blocks.filter(move |block| is(block) && self.setup.level_of(block).holds())
    }

    /// Those that hold this list.
    fn holders(&self, list: ListId) -> impl Iterator<Item = &Block> {
        self.strict(move |block| self.setup.list_of(block).id == list)
    }

    /// The one that this scheduled block started, when it holds.
    fn holder(&self, scheduled: ScheduledId) -> Option<&Block> {
        self.strict(|block| block.is_from(scheduled)).next()
    }

    fn held_lists(&self, now: Timestamp, mac: &dyn Mac) -> Vec<(ListId, ListHold)> {
        let hold = |list: &List| {
            let last = last_of(self.holders(list.id))?;
            let hold = ListHold {
                by: self.holders(list.id).map(|block| block.id).collect(),
                until: When::new(last.ends, now, mac),
                keeps: list.held(),
            };
            Some((list.id, hold))
        };
        self.setup.lists.iter().filter_map(hold).collect()
    }

    fn held_scheduled(&self, now: Timestamp, mac: &dyn Mac) -> Vec<(ScheduledId, ScheduledHold)> {
        let hold = |scheduled: &ScheduledBlock| {
            let hold = self.hold_on(scheduled.id, now, mac)?;
            Some((scheduled.id, hold))
        };
        self.setup.scheduled.iter().filter_map(hold).collect()
    }

    fn hold_on(&self, id: ScheduledId, now: Timestamp, mac: &dyn Mac) -> Option<ScheduledHold> {
        let block = self.holder(id)?;
        let scheduled = self.setup.scheduled_by_id(id);
        Some(ScheduledHold {
            until: When::new(block.ends, now, mac),
            list: scheduled.list,
            days: scheduled.days.clone(),
            hours: scheduled.hours,
            least: scheduled.level,
        })
    }

    /// Names the one of these that ends last. None of them is no refusal.
    fn refuse_looser<'a>(
        &self,
        held_by: impl Iterator<Item = &'a Block>,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<(), Refusal> {
        match last_of(held_by) {
            None => Ok(()),
            Some(block) => Err(Refusal::OnlyStricter {
                name: self.setup.name_of(block).into(),
                level: self.setup.level_of(block),
                until: When::new(block.ends, now, mac),
            }),
        }
    }

    fn end_early(&mut self, place: usize) {
        let block = self.here.blocks.remove(place);
        if let Source::Scheduled(id) = block.of {
            self.here.stopped.push(Stopped {
                id,
                until: block.ends,
            });
        }
    }

    /// New and changed scheduled blocks all come in here.
    fn put_scheduled(
        &mut self,
        mut scheduled: ScheduledBlock,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Reply, Refusal> {
        let id = scheduled.id;
        scheduled.name = check_name(
            &scheduled.name,
            self.setup
                .scheduled
                .iter()
                .filter(|other| other.id != id)
                .map(|other| &other.name),
        )?;
        let shown = self.setup.show_scheduled(&scheduled, now, mac);
        let hold = self.hold_on(id, now, mac);
        if hold.is_some_and(|hold| !hold.allows(&scheduled)) {
            self.refuse_looser(self.holder(id).into_iter(), now, mac)?;
        }
        // The hours alone could end it early, when the clock was set back.
        let at_least = self.holder(id).map(|block| block.ends);
        // A block that runs, or that was stopped, goes on to the new end.
        let ends = scheduled.run(now, mac).map(|(_, ends)| ends);
        match ends.max(at_least) {
            Some(ends) => {
                for block in &mut self.here.blocks {
                    if block.is_from(id) {
                        block.ends = ends;
                        if scheduled.level == Level::Locked {
                            block.lock();
                        }
                    }
                }
                for stopped in &mut self.here.stopped {
                    if stopped.id == id {
                        stopped.until = ends;
                    }
                }
            }
            None => {
                self.here.blocks.retain(|block| !block.is_from(id));
                self.here.stopped.retain(|stopped| stopped.id != id);
            }
        }
        match self.setup.scheduled.iter_mut().find(|one| one.id == id) {
            Some(old) => *old = scheduled,
            None => self.setup.scheduled.push(scheduled),
        }
        self.start_due(now, mac);
        Ok(Reply::ScheduledBlock(shown))
    }

    /// The scheduled block that starts next, and when.
    fn next(&self, now: Timestamp, mac: &dyn Mac) -> Option<(&ScheduledBlock, Timestamp)> {
        self.coming(now, mac).min_by_key(|(_, starts)| *starts)
    }

    /// What to tell the person about, when it became due after the one moment
    /// and not after the other.
    pub fn notices(&self, after: Timestamp, now: Timestamp, mac: &dyn Mac) -> Vec<Notice> {
        let is_due = |comes: Timestamp, before: i64| {
            let due = comes.after(-before);
            after < due && due <= now && now < comes
        };
        let starts = self.coming(now, mac).filter_map(|(one, starts)| {
            let (_, ends) = one.run(starts, mac)?;
            is_due(starts, BEFORE_START).then(|| Notice::BlockSoon {
                name: one.name.clone(),
                list: self.setup.list_by_id(one.list).name.clone(),
                level: one.level,
                until: When::new(ends, now, mac),
            })
        });
        // A break that lasts as long as its block has nothing after it.
        let breaks = self.here.blocks.iter().filter(|block| {
            let rest = block.rest.filter(|rest| rest.until < block.ends);
            rest.is_some_and(|rest| is_due(rest.until, BEFORE_BREAK_END))
        });
        let breaks = breaks.map(|block| Notice::BreakEnds {
            name: self.setup.name_of(block).into(),
        });
        starts.chain(breaks).collect()
    }

    /// Each scheduled block that is on and does not run, with its next start.
    fn coming(
        &self,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> impl Iterator<Item = (&ScheduledBlock, Timestamp)> {
        let waits = move |one: &&ScheduledBlock| {
            one.on && !self.here.blocks.iter().any(|block| block.is_from(one.id))
        };
        self.setup
            .scheduled
            .iter()
            .filter(waits)
            .filter_map(move |one| Some((one, one.hours.next(&one.days, now, mac)?)))
    }

    /// The one way for the command and the screens to act on a block.
    fn press(
        &mut self,
        press: Press,
        place: usize,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Reply, Refusal> {
        let name = self.name_at(place);
        match press {
            Press::Break(minutes) => {
                let length = BreakLength::new(minutes)?;
                if let Some(wait) = self.wait_for(Wish::Break(length), place, now, mac)? {
                    return Ok(wait);
                }
                let ends = self.here.blocks[place].take_break(length, now);
                Ok(Reply::OnBreak {
                    name,
                    until: When::new(ends, now, mac),
                })
            }
            Press::EndBreak => match self.here.blocks[place].rest.take() {
                Some(_) => Ok(Reply::BreakEnded(name)),
                None => Err(Refusal::NoBreak(name)),
            },
            Press::Stop => {
                if let Some(wait) = self.wait_for(Wish::Stop, place, now, mac)? {
                    return Ok(wait);
                }
                self.end_early(place);
                Ok(Reply::Stopped(name))
            }
            Press::KeepGoing => {
                self.here.blocks[place].keep_going();
                Ok(Reply::Done)
            }
        }
    }

    /// The reply when the person has to wait first.
    fn wait_for(
        &mut self,
        wish: Wish,
        place: usize,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Option<Reply>, Refusal> {
        let name = self.name_at(place);
        let level = self.setup.level_of(&self.here.blocks[place]);
        let block = &mut self.here.blocks[place];
        if level == Level::Locked {
            return Err(Refusal::Locked {
                name,
                until: When::new(block.ends, now, mac),
            });
        }
        Ok(match block.ask_for(wish, level, now, mac) {
            Answer::Now => None,
            Answer::Wait { seconds } => Some(Reply::Wait { name, seconds }),
        })
    }
}

fn last_of<'a>(blocks: impl Iterator<Item = &'a Block>) -> Option<&'a Block> {
    blocks.max_by_key(|block| block.ends)
}

impl Setup {
    fn new_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    /// New and changed lists both come in here.
    fn put_list(&mut self, mut list: List) -> Result<List, Refusal> {
        list.name = check_name(
            &list.name,
            self.lists
                .iter()
                .filter(|other| other.id != list.id)
                .map(|other| &other.name),
        )?;
        drop_repeats(&mut list.apps, |one, other| one.id == other.id);
        drop_repeats(&mut list.sites, |one, other| one == other);
        if list.apps.is_empty() && list.sites.is_empty() {
            return Err(Refusal::NoItems);
        }
        match self.lists.iter_mut().find(|other| other.id == list.id) {
            Some(old) => *old = list.clone(),
            None => self.lists.push(list.clone()),
        }
        Ok(list)
    }

    fn list_of(&self, block: &Block) -> &List {
        self.list_by_id(match block.of {
            Source::Instant { list, .. } => list,
            Source::Scheduled(id) => self.scheduled_by_id(id).list,
        })
    }

    fn level_of(&self, block: &Block) -> Level {
        match block.of {
            Source::Instant { level, .. } => level,
            Source::Scheduled(id) => self.scheduled_by_id(id).level,
        }
    }

    fn name_of(&self, block: &Block) -> &str {
        match block.of {
            Source::Instant { list, .. } => &self.list_by_id(list).name,
            Source::Scheduled(id) => &self.scheduled_by_id(id).name,
        }
    }

    fn list_by_id(&self, id: ListId) -> &List {
        self.lists
            .iter()
            .find(|list| list.id == id)
            .expect("a list goes only after all that use it")
    }

    fn scheduled_by_id(&self, id: ScheduledId) -> &ScheduledBlock {
        self.scheduled
            .iter()
            .find(|scheduled| scheduled.id == id)
            .expect("a scheduled block goes together with its running one")
    }

    fn show_scheduled(
        &self,
        scheduled: &ScheduledBlock,
        now: Timestamp,
        mac: &dyn Mac,
    ) -> Scheduled {
        let next = scheduled.hours.next(&scheduled.days, now, mac);
        Scheduled {
            id: scheduled.id,
            name: scheduled.name.clone(),
            list_id: scheduled.list,
            list: self.list_by_id(scheduled.list).name.clone(),
            days: scheduled.days.clone(),
            hours: scheduled.hours,
            level: scheduled.level,
            on: scheduled.on,
            next: next.map(|next| When::new(next, now, mac)),
        }
    }

    fn show(&self, block: &Block, now: Timestamp, mac: &dyn Mac) -> Running {
        let when = |at| When::new(at, now, mac);
        Running {
            id: block.id,
            name: self.name_of(block).into(),
            list: self.list_of(block).id,
            scheduled: match block.of {
                Source::Instant { .. } => None,
                Source::Scheduled(id) => Some(id),
            },
            level: self.level_of(block),
            started: when(block.started),
            seconds_left: block.ends.0 - now.0,
            until: when(block.ends),
            break_from: block.rest.map(|rest| when(rest.from)),
            break_until: block.rest.map(|rest| when(rest.until)),
            wait: block.wait(),
            stage: block.stage(now, mac),
        }
    }

    /// By its name in any case, else by its ID.
    fn list(&self, text: &str) -> Result<&List, Refusal> {
        find(&self.lists, text, |list| &list.name, |list| list.id.0)
            .ok_or_else(|| Refusal::NoSuchList(text.into()))
    }

    /// By its name in any case, else by its ID.
    fn scheduled(&self, text: &str) -> Result<&ScheduledBlock, Refusal> {
        find(&self.scheduled, text, |one| &one.name, |one| one.id.0)
            .ok_or_else(|| Refusal::NoSuchScheduled(text.into()))
    }
}

fn find<'a, T>(
    all: &'a [T],
    text: &str,
    name: impl Fn(&T) -> &str,
    id: impl Fn(&T) -> u64,
) -> Option<&'a T> {
    let text = text.trim();
    all.iter().find(|one| same(name(one), text)).or_else(|| {
        let number: u64 = text.parse().ok()?;
        all.iter().find(|one| id(one) == number)
    })
}

/// People and the command find things by name, so no two are the same.
fn check_name<'a>(
    name: &str,
    mut others: impl Iterator<Item = &'a String>,
) -> Result<String, Refusal> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Refusal::NoName);
    }
    match others.find(|other| same(other, name)) {
        Some(other) => Err(Refusal::NameTaken(other.clone())),
        None => Ok(name.into()),
    }
}

/// Keeps the first of each.
fn drop_repeats<T>(items: &mut Vec<T>, same: impl Fn(&T, &T) -> bool) {
    let mut kept: Vec<T> = Vec::new();
    for item in items.drain(..) {
        if !kept.iter().any(|one| same(one, &item)) {
            kept.push(item);
        }
    }
    *items = kept;
}

fn remove<T>(items: &mut Vec<T>, is: impl Fn(&T) -> bool) -> Option<T> {
    let place = items.iter().position(is)?;
    Some(items.remove(place))
}

fn find_apps(typed: &[String], mac: &dyn Mac) -> Result<Vec<App>, Refusal> {
    let find = |text: &String| {
        let text = text.trim();
        let refuse = |name: &str| Refusal::CantBlock(name.into());
        if let Some(name) = never_blocked(text) {
            return Err(refuse(name));
        }
        let app = mac
            .find_app(text)
            .ok_or_else(|| Refusal::NoSuchApp(text.into()))?;
        // The same app under another name, such as its name in French.
        never_blocked(&app.id).map_or(Ok(app), |name| Err(refuse(name)))
    };
    typed.iter().map(find).collect()
}

fn read_sites(typed: &[String]) -> Result<Vec<Site>, Refusal> {
    typed.iter().map(|text| text.parse()).collect()
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use alloc::vec;

    use super::*;

    /// A Mac with a few apps.
    struct TestMac;

    impl Mac for TestMac {
        fn find_app(&self, text: &str) -> Option<App> {
            let apps = [
                ("com.tinyspeck.slackmacgap", "Slack"),
                ("com.apple.systempreferences", "Réglages Système"),
            ];
            let (id, name) = apps
                .into_iter()
                .find(|(id, name)| [*id, name].contains(&text))?;
            Some(App {
                id: id.into(),
                name: name.into(),
            })
        }

        /// The clocks go forward on Sunday 28 March 2027, at 02:00.
        fn offset_at(&self, at: Timestamp) -> i32 {
            if at < Timestamp(1_806_195_600) {
                3600
            } else {
                7200
            }
        }
    }

    /// A time in the week of Monday 22 March 2027, as the Mac's clock shows
    /// it. `day` 0 is the Monday.
    fn at(day: i64, hours: i64, minutes: i64) -> Timestamp {
        let local = 1_805_673_600 + ((day * 24 + hours) * 60 + minutes) * 60;
        let winter = Timestamp(local - 3600);
        Timestamp(local - i64::from(TestMac.offset_at(winter)))
    }

    fn start(list: &str, length: &str, level: &str) -> Request {
        Request::Start {
            list: list.into(),
            length: length.into(),
            level: level.into(),
        }
    }

    fn new_list(name: &str, apps: &[&str], sites: &[&str]) -> Request {
        Request::NewList {
            name: name.into(),
            apps: apps.iter().map(|app| (*app).into()).collect(),
            sites: sites.iter().map(|site| (*site).into()).collect(),
        }
    }

    fn take_break(minutes: u32, block: &str) -> Request {
        Request::Break {
            minutes,
            block: Some(block.into()),
        }
    }

    fn new_scheduled(
        name: &str,
        days: Option<&str>,
        start: &str,
        end: &str,
        level: &str,
    ) -> Request {
        Request::NewScheduled {
            name: name.into(),
            list: "Social".into(),
            days: days.map(Into::into),
            start: start.into(),
            end: end.into(),
            level: level.into(),
        }
    }

    /// Changes `Work`. Each field is named as in the command.
    fn change_work(fields: &[(&str, &str)]) -> Request {
        let field = |name| {
            let (_, value) = fields.iter().find(|(field, _)| *field == name)?;
            Some((*value).into())
        };
        Request::ChangeScheduled {
            block: "Work".into(),
            name: field("name"),
            list: field("list"),
            days: field("days"),
            start: field("start"),
            end: field("end"),
            level: field("level"),
        }
    }

    fn change_social(add_sites: &[&str], remove_sites: &[&str]) -> Request {
        let texts = |sites: &[&str]| sites.iter().map(|site| (*site).into()).collect();
        Request::ChangeList {
            list: "Social".into(),
            name: None,
            add_apps: vec![],
            add_sites: texts(add_sites),
            remove_apps: vec![],
            remove_sites: texts(remove_sites),
        }
    }

    fn switch(block: &str, on: bool) -> Request {
        Request::SwitchScheduled {
            block: block.into(),
            on,
        }
    }

    fn status(state: &mut State, now: Timestamp) -> Status {
        match state.answer(Request::Status, now, &TestMac) {
            Ok(Reply::Status(status)) => status,
            other => panic!("{other:?} is no status"),
        }
    }

    #[test]
    fn refuses_what_cant_work_and_changes_nothing() {
        // Given
        let mut state = State::default();
        let social = new_list("Social", &[], &["youtube.com"]);
        let work = |name: &str, days: &str, end: &str| {
            let days = Some(days).filter(|days| !days.is_empty());
            new_scheduled(name, days, "09:00", end, "easy")
        };
        for request in [
            social,
            start("Social", "1h", "easy"),
            work("Work", "tue", "17:00"),
            work("Gym", "tue", "17:00"),
            switch("Gym", false),
        ] {
            state.answer(request, at(0, 9, 0), &TestMac).unwrap();
        }
        let cant_block = |name: &str| Refusal::CantBlock(name.into());
        let table = [
            (new_list(" ", &["Slack"], &[]), Refusal::NoName),
            (
                new_list("social", &["Slack"], &[]),
                Refusal::NameTaken("Social".into()),
            ),
            (new_list("Work", &[], &[]), Refusal::NoItems),
            (
                new_list("Work", &[], &["youtube"]),
                Refusal::NotASite("youtube".into()),
            ),
            (
                new_list("Work", &["Nope"], &[]),
                Refusal::NoSuchApp("Nope".into()),
            ),
            (new_list("Work", &["Finder"], &[]), cant_block("Finder")),
            (
                new_list("Work", &["com.apple.systempreferences"], &[]),
                cant_block("System Settings"),
            ),
            (
                new_list("Work", &["Réglages Système"], &[]),
                cant_block("System Settings"),
            ),
            (new_list("Work", &["Embargo"], &[]), cant_block("Embargo")),
            (change_social(&[], &["youtube.com"]), Refusal::NoItems),
            (
                start("Social", "4m", "easy"),
                Refusal::BadLength("4m".into()),
            ),
            (
                start("Social", "1441m", "easy"),
                Refusal::BadLength("1441m".into()),
            ),
            (take_break(4, "Social"), Refusal::BadBreak(4)),
            (take_break(7, "Social"), Refusal::BadBreak(7)),
            (take_break(35, "Social"), Refusal::BadBreak(35)),
            (work(" ", "tue", "17:00"), Refusal::NoName),
            (work("Run", "", "17:00"), Refusal::NoDay),
            (
                work("Run", "tue", "09:00"),
                Refusal::SameTime("09:00".parse().unwrap()),
            ),
            (
                Request::DeleteList {
                    list: "Social".into(),
                },
                Refusal::ListInUse {
                    list: "Social".into(),
                    by: vec!["Work".into(), "Gym".into()],
                },
            ),
        ];
        for (request, expected) in table {
            let before = state.clone();
            // When
            let answer = state.answer(request.clone(), at(0, 9, 0), &TestMac);
            // Then
            assert_eq!(answer, Err(expected), "{request:?}");
            assert_eq!(state, before, "{request:?}");
        }
    }

    #[test]
    fn changes_the_first_list_when_the_person_comes_back_to_it() {
        let first = |sites: &[&str]| {
            Request::FirstList(Choice {
                name: "Distractions".into(),
                apps: vec![],
                sites: sites.iter().map(|site| (*site).into()).collect(),
            })
        };
        let fewer = first(&["youtube.com"]);
        let from_terminal = Request::ChangeList {
            list: "Distractions".into(),
            name: None,
            add_apps: vec![],
            add_sites: vec!["vimeo.com".into()],
            remove_apps: vec![],
            remove_sites: vec![],
        };
        for both in [
            [fewer.clone(), from_terminal.clone()],
            [from_terminal, fewer.clone()],
        ] {
            // Given
            let mut state = State::default();
            let mut ask = |request| state.answer(request, at(0, 9, 0), &TestMac).unwrap();
            ask(first(&["youtube.com", "x.com"]));
            ask(Request::FirstStep(FirstStep::List));
            // When
            for request in both.into_iter().chain([fewer.clone()]) {
                ask(request);
            }
            // Then
            let Reply::Lists(lists) = ask(Request::Lists) else {
                panic!("the answer holds the lists");
            };
            let lists: Vec<_> = lists
                .iter()
                .map(|list| {
                    let sites: Vec<_> = list.sites.iter().map(Site::as_str).collect();
                    (list.name.as_str(), sites)
                })
                .collect();
            assert_eq!(lists, [("Distractions", vec!["youtube.com", "vimeo.com"])]);
        }
    }

    #[test]
    fn blocks_what_each_running_block_holds_until_it_ends() {
        // Given
        let mut state = State::default();
        for request in [
            new_list("Social", &["Slack"], &["youtube.com"]),
            new_list("Video", &[], &["youtube.com"]),
        ] {
            state.answer(request, at(0, 9, 0), &TestMac).unwrap();
        }
        let slack: &[&str] = &["com.tinyspeck.slackmacgap"];
        let youtube: &[&str] = &["youtube.com"];
        let table = [
            (
                at(0, 14, 0),
                Some(start("Social", "2h", "easy")),
                slack,
                youtube,
            ),
            (
                at(0, 14, 30),
                Some(start("Video", "1h", "locked")),
                slack,
                youtube,
            ),
            (at(0, 14, 40), Some(take_break(15, "Social")), &[], youtube),
            (at(0, 14, 54), None, &[], youtube),
            (at(0, 14, 55), None, slack, youtube),
            (at(0, 15, 30), None, slack, youtube),
            (at(0, 15, 59), None, slack, youtube),
            (at(0, 16, 0), None, &[], &[]),
        ];
        for (when, request, apps, sites) in table {
            // When
            match request {
                Some(request) => drop(state.answer(request, when, &TestMac).unwrap()),
                None => state.tick(when, &TestMac),
            }
            // Then
            let held = state.held();
            assert_eq!(held.apps, apps, "{when:?}");
            assert_eq!(held.sites, sites, "{when:?}");
        }
    }

    #[test]
    fn says_until_when_blocks_run_also_on_a_break() {
        // Given
        let mut state = State::default();
        for (request, when) in [
            (new_list("Social", &[], &["youtube.com"]), at(0, 14, 0)),
            (new_list("Video", &[], &["vimeo.com"]), at(0, 14, 0)),
            (start("Social", "1h", "easy"), at(0, 14, 0)),
            (start("Video", "2h", "easy"), at(0, 14, 10)),
            (take_break(15, "Social"), at(0, 14, 20)),
            (take_break(15, "Video"), at(0, 14, 20)),
        ] {
            state.answer(request, when, &TestMac).unwrap();
        }
        for (now, until) in [(at(0, 14, 20), Some("16:10")), (at(0, 16, 10), None)] {
            // When
            state.tick(now, &TestMac);
            // Then
            let runs_until = state.runs_until(now, &TestMac);
            assert_eq!(runs_until.map(|when| when.to_string()).as_deref(), until);
        }
    }

    #[test]
    fn waits_longer_after_each_break_on_hard() {
        // Given
        #[derive(Clone, Copy, Debug)]
        enum Ask {
            Break,
            EndBreak,
            Stop,
            KeepGoing,
        }
        use Ask::*;
        const DONE: i64 = 0;
        /// The level, then when each request comes, what it is, how long the
        /// answer says to wait, and whether everything is open after it.
        type Run = (&'static str, &'static [(i64, Ask, i64, bool)]);
        let runs: [Run; 7] = [
            (
                "hard",
                &[
                    (0, Break, 30, false),
                    (29, Break, 1, false),
                    (30, Break, DONE, true),
                    (40, Stop, 60, true),
                    (100, Stop, DONE, true),
                ],
            ),
            (
                "hard",
                &[
                    (0, Break, 30, false),
                    (30, Break, DONE, true),
                    (31, EndBreak, DONE, false),
                    (31, Break, 60, false),
                    (91, Break, DONE, true),
                    (92, EndBreak, DONE, false),
                    (92, Break, 120, false),
                    (212, Break, DONE, true),
                    (213, EndBreak, DONE, false),
                    (213, Break, 240, false),
                    (453, Break, DONE, true),
                    (454, EndBreak, DONE, false),
                    (454, Break, 480, false),
                    (934, Break, DONE, true),
                    (935, EndBreak, DONE, false),
                    (935, Break, 480, false),
                ],
            ),
            ("hard", &[(0, Break, 30, false), (149, Break, DONE, true)]),
            ("hard", &[(0, Break, 30, false), (150, Break, 30, false)]),
            (
                "hard",
                &[
                    (0, Break, 30, false),
                    (20, KeepGoing, DONE, false),
                    (40, Break, 30, false),
                ],
            ),
            (
                "hard",
                &[
                    (0, Break, 30, false),
                    (30, Break, DONE, true),
                    (40, Stop, 60, true),
                    (50, KeepGoing, DONE, true),
                    (110, Stop, 60, true),
                    (329, KeepGoing, DONE, true),
                    (330, KeepGoing, DONE, false),
                ],
            ),
            ("easy", &[(0, Break, DONE, true), (0, Stop, DONE, true)]),
        ];
        for (level, asks) in runs {
            let begin = at(0, 14, 0);
            let mut state = State::default();
            for request in [
                new_list("Social", &["Slack"], &[]),
                start("Social", "24h", level),
            ] {
                state.answer(request, begin, &TestMac).unwrap();
            }
            for (seconds, ask, wait, open) in asks {
                let request = match ask {
                    Break => take_break(5, "Social"),
                    EndBreak => Request::EndBreak { block: None },
                    Stop => Request::Stop { block: None },
                    KeepGoing => Request::Press {
                        block: BlockId(2),
                        press: Press::KeepGoing,
                    },
                };
                // When
                // Saved and read again, as when the app restarts.
                let saved = serde_json::to_string(&state).unwrap();
                state = serde_json::from_str(&saved).unwrap();
                let reply = state
                    .answer(request, begin.after(*seconds), &TestMac)
                    .unwrap();
                // Then
                let waited = match reply {
                    Reply::Wait { seconds, .. } => seconds,
                    _ => DONE,
                };
                let is_open = state.held() == Held::default();
                assert_eq!((waited, is_open), (*wait, *open), "{ask:?} at {seconds} s");
            }
        }
    }

    #[test]
    fn presses_only_the_block_a_screen_names() {
        let stop = Request::Press {
            block: BlockId(2),
            press: Press::Stop,
        };
        let table = [
            (at(0, 10, 0).after(-1), Ok(Reply::Stopped("Social".into()))),
            (at(0, 10, 0), Err(Refusal::NoSuchBlock("2".into()))),
        ];
        for (pressed, expected) in table {
            // Given
            let mut state = State::default();
            for request in [
                new_list("Social", &["Slack"], &[]),
                start("Social", "1h", "easy"),
                new_list("2", &["Slack"], &[]),
                start("2", "3h", "easy"),
            ] {
                state.answer(request, at(0, 9, 0), &TestMac).unwrap();
            }
            // When
            let answer = state.answer(stop.clone(), pressed, &TestMac);
            // Then
            assert_eq!(answer, expected);
            let left = status(&mut state, pressed).running;
            let names: Vec<_> = left.iter().map(|block| block.name.as_str()).collect();
            assert_eq!(names, ["2"]);
        }
    }

    #[test]
    fn runs_a_scheduled_block_in_its_hours() {
        // Given
        let day = ("mon", "09:00", "17:00");
        let night = ("sat", "22:00", "07:00");
        let short = ("sat", "22:00", "01:30");
        let every = ("every day", "09:00", "17:00");
        let table = [
            (day, at(0, 8, 59), None),
            (day, at(0, 9, 0), Some(at(0, 17, 0))),
            (day, at(0, 16, 59), Some(at(0, 17, 0))),
            (day, at(0, 17, 0), None),
            (day, at(1, 12, 0), None),
            (every, at(1, 12, 0), Some(at(1, 17, 0))),
            // The clocks go forward in this night.
            (night, at(5, 22, 0), Some(at(6, 7, 0))),
            (night, at(6, 6, 59), Some(at(6, 7, 0))),
            (night, at(6, 7, 0), None),
            (short, at(6, 1, 29), Some(at(6, 1, 30))),
        ];
        for ((days, start, end), now, ends) in table {
            let made = |days, start| new_scheduled("Work", Some(days), start, end, "easy");
            let ways = [
                vec![made(days, start)],
                vec![
                    made(days, start),
                    switch("Work", false),
                    switch("Work", true),
                ],
                vec![made("wed", start), change_work(&[("days", days)])],
                vec![made(days, "08:00"), change_work(&[("start", start)])],
            ];
            for way in ways {
                let mut state = State::default();
                let social = new_list("Social", &["Slack"], &[]);
                state.answer(social, now, &TestMac).unwrap();
                // When
                for request in way.clone() {
                    state.answer(request, now, &TestMac).unwrap();
                }
                // Then
                let running = status(&mut state, now).running;
                let until = running.first().map(|block| block.until.at);
                assert_eq!(until, ends, "{now:?} after {way:?}");
                state.answer(switch("Work", false), now, &TestMac).unwrap();
                let off = status(&mut state, now);
                assert_eq!((off.running, off.next), (vec![], None), "{now:?}");
            }
        }
    }

    #[test]
    fn looks_the_same_until_more_than_the_time_changed() {
        // Given
        let mut state = State::default();
        for request in [
            new_list("Social", &["Slack"], &[]),
            start("Social", "1h", "easy"),
        ] {
            state.answer(request, at(0, 9, 0), &TestMac).unwrap();
        }
        let before = state.view(at(0, 9, 0), &TestMac).without_time();
        // When
        let later = state.view(at(0, 9, 1), &TestMac).without_time();
        let rest = take_break(5, "Social");
        state.answer(rest, at(0, 9, 1), &TestMac).unwrap();
        let on_break = state.view(at(0, 9, 1), &TestMac).without_time();
        // Then
        assert_eq!(later, before);
        assert_ne!(on_break, before);
    }

    #[test]
    fn tells_once_before_a_start_and_a_break_end() {
        // Given
        let mut state = State::default();
        for request in [
            new_list("Social", &["Slack"], &[]),
            new_scheduled("Work", Some("mon"), "09:00", "12:00", "hard"),
            new_scheduled("News", Some("mon"), "09:00", "12:00", "easy"),
            switch("News", false),
            start("Social", "4h", "easy"),
        ] {
            state.answer(request, at(0, 8, 0), &TestMac).unwrap();
        }
        let mut told = Vec::new();
        let mut watch = |state: &mut State, from: Timestamp, until: Timestamp| {
            for second in 1..=until.0 - from.0 {
                let now = from.after(second);
                state.tick(now, &TestMac);
                let notices = state.notices(now.after(-1), now, &TestMac);
                told.extend(notices.into_iter().map(|notice| (now, notice)));
            }
        };
        // When
        let mut restarted = state.clone();
        watch(&mut state, at(0, 8, 50), at(0, 9, 1));
        let rest = take_break(5, "Social");
        state.answer(rest, at(0, 10, 0), &TestMac).unwrap();
        watch(&mut state, at(0, 10, 0), at(0, 10, 6));
        watch(&mut restarted, at(0, 8, 56), at(0, 9, 1));
        // Then
        let soon = Notice::BlockSoon {
            name: "Work".into(),
            list: "Social".into(),
            level: Level::Hard,
            until: When::new(at(0, 12, 0), at(0, 8, 55), &TestMac),
        };
        let ends = Notice::BreakEnds {
            name: "Social".into(),
        };
        assert_eq!(told, [(at(0, 8, 55), soon), (at(0, 10, 4), ends)]);
    }

    #[test]
    fn gets_only_stricter_while_hard_runs() {
        // Given
        let monday = at(0, 10, 0);
        let work_on = |level: &str| {
            let mut state = State::default();
            for request in [
                new_list("Social", &["Slack"], &["youtube.com"]),
                new_list("Video", &[], &["vimeo.com"]),
                start("Social", "24h", "easy"),
                new_scheduled("Work", Some("mon"), "09:00", "17:00", level),
            ] {
                state.answer(request, monday, &TestMac).unwrap();
            }
            state
        };
        let delete_list = Request::DeleteList {
            list: "Social".into(),
        };
        let delete_work = Request::DeleteScheduled {
            block: "Work".into(),
        };
        let looser = [
            change_social(&[], &["youtube.com"]),
            delete_list.clone(),
            change_work(&[("start", "09:30")]),
            change_work(&[("end", "16:59")]),
            change_work(&[("days", "tue")]),
            change_work(&[("level", "easy")]),
            change_work(&[("list", "Video")]),
            switch("Work", false),
            delete_work,
            Request::ComeBack(false),
        ];
        let stricter = [
            change_social(&["x.com"], &[]),
            change_work(&[("name", "Focus")]),
            change_work(&[("end", "18:00")]),
            change_work(&[("end", "08:00")]),
            change_work(&[("days", "mon,tue")]),
            change_work(&[("level", "locked")]),
        ];
        let refused = Refusal::OnlyStricter {
            name: "Work".into(),
            level: Level::Hard,
            until: When::new(at(0, 17, 0), monday, &TestMac),
        };
        let in_use = Refusal::ListInUse {
            list: "Social".into(),
            by: vec!["Work".into()],
        };
        let rows = (looser.iter().map(|request| (request, true)))
            .chain(stricter.iter().map(|request| (request, false)));
        for (request, is_looser) in rows {
            for (level, refusal) in [
                ("hard", is_looser.then_some(&refused)),
                ("easy", (*request == delete_list).then_some(&in_use)),
            ] {
                // When
                let answer = work_on(level).answer(request.clone(), monday, &TestMac);
                // Then
                assert_eq!(answer.err().as_ref(), refusal, "{request:?} on {level}");
            }
        }
    }

    #[test]
    fn lets_nobody_out_of_a_block_by_changing_it() {
        // Given
        let mut state = State::default();
        for (seconds, request) in [
            (0, new_list("Social", &["Slack"], &[])),
            (
                0,
                new_scheduled("Work", Some("mon"), "09:00", "17:00", "hard"),
            ),
            (0, take_break(5, "Work")),
            (30, take_break(5, "Work")),
            (31, Request::Stop { block: None }),
        ] {
            state
                .answer(request, at(0, 10, 0).after(seconds), &TestMac)
                .unwrap();
        }
        // When
        let lock = change_work(&[("level", "locked")]);
        state.answer(lock, at(0, 10, 1), &TestMac).unwrap();
        // Then
        assert_ne!(state.held(), Held::default());
        for request in [take_break(5, "Work"), Request::Stop { block: None }] {
            let refused = Refusal::Locked {
                name: "Work".into(),
                until: When::new(at(0, 17, 0), at(0, 10, 2), &TestMac),
            };
            let answer = state.answer(request, at(0, 10, 2), &TestMac);
            assert_eq!(answer, Err(refused));
        }
        // When
        // The clock was set back to before its hours.
        let rename = change_work(&[("name", "Focus")]);
        state.answer(rename, at(0, 8, 0), &TestMac).unwrap();
        // Then
        let running = status(&mut state, at(0, 8, 0)).running;
        assert_eq!(running[0].until.at, at(0, 17, 0));
    }

    #[test]
    fn ends_every_locked_block_with_one_pass_in_7_days() {
        // Given
        let monday = at(-7, 10, 0);
        let mut state = State::default();
        for request in [
            new_list("Social", &["Slack"], &[]),
            new_list("Video", &[], &["youtube.com"]),
        ] {
            state.answer(request, monday, &TestMac).unwrap();
        }
        assert_eq!(state.use_pass(monday, &TestMac), Err(Refusal::NoLocked));
        for request in [
            new_scheduled("Work", Some("every-day"), "09:00", "17:00", "locked"),
            start("Social", "24h", "locked"),
            start("Video", "24h", "hard"),
        ] {
            state.answer(request, monday, &TestMac).unwrap();
        }
        let again = When::new(at(0, 10, 0), at(0, 9, 59), &TestMac);
        let used = Refusal::PassUsed { again };
        for (now, pass, after) in [
            (monday, Some(Ok(())), &["Video"][..]),
            (at(-6, 9, 0), None, &["Video", "Work"]),
            (at(0, 10, 0).after(-1), Some(Err(used)), &["Work"]),
            (at(0, 10, 0), Some(Ok(())), &[]),
        ] {
            // When
            state.tick(now, &TestMac);
            let answer = pass.is_some().then(|| state.use_pass(now, &TestMac));
            state.tick(now, &TestMac);
            // Then
            assert_eq!(answer, pass, "{now:?}");
            let running = status(&mut state, now).running;
            let names: Vec<&str> = running.iter().map(|block| block.name.as_str()).collect();
            assert_eq!(names, after, "{now:?}");
        }
    }

    #[test]
    fn comes_back_at_its_next_time_after_an_early_stop() {
        // Given
        let mut state = State::default();
        for (now, request) in [
            (at(0, 9, 0), new_list("Social", &["Slack"], &[])),
            (
                at(0, 9, 0),
                new_scheduled("Work", Some("every-day"), "09:00", "17:00", "easy"),
            ),
            (at(0, 10, 0), Request::Stop { block: None }),
        ] {
            state.answer(request, now, &TestMac).unwrap();
        }
        for (now, runs) in [
            (at(0, 10, 1), false),
            (at(0, 16, 59), false),
            (at(1, 9, 0), true),
        ] {
            // When
            state.tick(now, &TestMac);
            // Then
            assert_eq!(state.held() != Held::default(), runs, "{now:?}");
        }
    }
}
