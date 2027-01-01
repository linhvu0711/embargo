//! All that Embargo knows, and the one place where it changes.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::block::{Answer, Block, BreakLength, Source, Wish};
use crate::list::{never_blocked, same};
use crate::{
    App, BlockId, Held, Length, Level, List, ListId, Mac, Refusal, Reply, Request, Running, Site,
    Status, Timestamp, When,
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
}

/// What is true on this Mac alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Here {
    blocks: Vec<Block>,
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

    /// Does what time alone brings. Called often, and it catches up after
    /// any gap.
    pub fn tick(&mut self, now: Timestamp, _mac: &dyn Mac) {
        self.here.blocks.retain(|block| now < block.ends);
        for block in &mut self.here.blocks {
            block.tick(now);
        }
    }

    /// What the running blocks together hold. One on a break holds nothing.
    pub fn held(&self) -> Held {
        let mut held = Held::default();
        for block in &self.here.blocks {
            if block.break_ends.is_some() {
                continue;
            }
            let list = self.setup.list_of(block);
            held.apps.extend(list.apps.iter().map(|app| app.id.clone()));
            held.sites
                .extend(list.sites.iter().map(|site| site.as_str().into()));
        }
        drop_repeats(&mut held.apps, String::eq);
        drop_repeats(&mut held.sites, String::eq);
        held
    }

    /// Whether everything that a block names is there. Only a file that
    /// Embargo didn't write can fail this.
    pub fn is_sound(&self) -> bool {
        self.here.blocks.iter().all(|block| {
            let Source::Instant { list, .. } = block.of;
            self.setup.lists.iter().any(|one| one.id == list)
        })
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
                let list = List {
                    id: ListId(self.setup.new_id()),
                    name,
                    apps: find_apps(&apps, mac)?,
                    sites: read_sites(&sites)?,
                };
                self.setup.put_list(list).map(Reply::List)
            }
            Request::ChangeList {
                list,
                name,
                add_apps,
                add_sites,
                remove_apps,
                remove_sites,
            } => {
                let mut list = self.setup.list(&list)?.clone();
                // Looked up on the list itself, so an app that left the Mac
                // can still go.
                for text in &remove_apps {
                    let text = text.trim();
                    remove(&mut list.apps, |app| app.is(text)).ok_or_else(|| {
                        Refusal::NotOnList {
                            item: text.into(),
                            list: list.name.clone(),
                        }
                    })?;
                }
                for site in read_sites(&remove_sites)? {
                    remove(&mut list.sites, |one| *one == site).ok_or_else(|| {
                        Refusal::NotOnList {
                            item: site.as_str().into(),
                            list: list.name.clone(),
                        }
                    })?;
                }
                list.apps.extend(find_apps(&add_apps, mac)?);
                list.sites.extend(read_sites(&add_sites)?);
                list.name = name.unwrap_or(list.name);
                self.setup.put_list(list).map(Reply::List)
            }
            Request::DeleteList { list } => {
                let List { id, name, .. } = self.setup.list(&list)?.clone();
                let setup = &self.setup;
                self.here
                    .blocks
                    .retain(|block| setup.list_of(block).id != id);
                self.setup.lists.retain(|list| list.id != id);
                Ok(Reply::Deleted(name))
            }
            Request::Status => Ok(Reply::Status(Status {
                running: self
                    .here
                    .blocks
                    .iter()
                    .map(|block| self.setup.show(block, now, mac))
                    .collect(),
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
                    now.after(length.seconds()),
                );
                let shown = self.setup.show(&block, now, mac);
                self.here.blocks.push(block);
                Ok(Reply::Started(shown))
            }
            Request::Break { minutes, block } => {
                let length = BreakLength::new(minutes)?;
                let place = self.place_of(block.as_deref())?;
                if let Some(wait) = self.wait_for(Wish::Break, place, now, mac)? {
                    return Ok(wait);
                }
                let ends = self.here.blocks[place].take_break(length, now);
                Ok(Reply::OnBreak {
                    name: self.name_at(place),
                    until: When::new(ends, now, mac),
                })
            }
            Request::EndBreak { block } => {
                let place = self.place_of(block.as_deref())?;
                let name = self.name_at(place);
                match self.here.blocks[place].break_ends.take() {
                    Some(_) => Ok(Reply::BreakEnded(name)),
                    None => Err(Refusal::NoBreak(name)),
                }
            }
            Request::Stop { block } => {
                let place = self.place_of(block.as_deref())?;
                if let Some(wait) = self.wait_for(Wish::Stop, place, now, mac)? {
                    return Ok(wait);
                }
                let name = self.name_at(place);
                self.here.blocks.remove(place);
                Ok(Reply::Stopped(name))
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
            places(&|block| text.is_none_or(|text| same(&self.setup.list_of(block).name, text)));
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
        self.setup.list_of(&self.here.blocks[place]).name.clone()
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
        Ok(match block.ask_for(wish, level, now) {
            Answer::Now => None,
            Answer::Wait { seconds } => Some(Reply::Wait { name, seconds }),
        })
    }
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
        let Source::Instant { list, .. } = block.of;
        self.lists
            .iter()
            .find(|one| one.id == list)
            .expect("a list goes only together with its blocks")
    }

    fn level_of(&self, block: &Block) -> Level {
        let Source::Instant { level, .. } = block.of;
        level
    }

    fn show(&self, block: &Block, now: Timestamp, mac: &dyn Mac) -> Running {
        Running {
            id: block.id,
            name: self.list_of(block).name.clone(),
            level: self.level_of(block),
            seconds_left: block.ends.0 - now.0,
            until: When::new(block.ends, now, mac),
            break_until: block.break_ends.map(|ends| When::new(ends, now, mac)),
        }
    }

    /// By its name in any case, else by its ID.
    fn list(&self, text: &str) -> Result<&List, Refusal> {
        find(&self.lists, text, |list| &list.name, |list| list.id.0)
            .ok_or_else(|| Refusal::NoSuchList(text.into()))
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

    #[test]
    fn refuses_what_cant_work_and_changes_nothing() {
        // Given
        let mut state = State::default();
        let social = new_list("Social", &[], &["youtube.com"]);
        for request in [social, start("Social", "1h", "easy")] {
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
            (
                Request::ChangeList {
                    list: "Social".into(),
                    name: None,
                    add_apps: vec![],
                    add_sites: vec![],
                    remove_apps: vec![],
                    remove_sites: vec!["youtube.com".into()],
                },
                Refusal::NoItems,
            ),
            (start("Social", "4m", "easy"), Refusal::BadLength),
            (start("Social", "1441m", "easy"), Refusal::BadLength),
            (take_break(4, "Social"), Refusal::BadBreak),
            (take_break(7, "Social"), Refusal::BadBreak),
            (take_break(35, "Social"), Refusal::BadBreak),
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
    fn waits_longer_after_each_break_on_hard() {
        // Given
        #[derive(Clone, Copy, Debug)]
        enum Ask {
            Break,
            EndBreak,
            Stop,
        }
        use Ask::*;
        const DONE: i64 = 0;
        /// The level, then when each request comes, what it is, how long the
        /// answer says to wait, and whether everything is open after it.
        type Run = (&'static str, &'static [(i64, Ask, i64, bool)]);
        let runs: [Run; 5] = [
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
}
