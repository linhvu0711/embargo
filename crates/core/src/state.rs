//! All that Embargo knows, and the one place where it changes.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::list::{never_blocked, same};
use crate::{App, List, ListId, Mac, Refusal, Reply, Request, Site, Timestamp};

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
struct Here {}

impl State {
    /// A refused request changes nothing.
    pub fn answer(
        &mut self,
        request: Request,
        _now: Timestamp,
        mac: &dyn Mac,
    ) -> Result<Reply, Refusal> {
        let mut next = self.clone();
        let reply = next.carry_out(request, mac)?;
        *self = next;
        Ok(reply)
    }

    fn carry_out(&mut self, request: Request, mac: &dyn Mac) -> Result<Reply, Refusal> {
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
                self.setup.lists.retain(|list| list.id != id);
                Ok(Reply::Deleted(name))
            }
        }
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
        let number = text.parse().ok()?;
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
    }

    const NOW: Timestamp = Timestamp(1_800_000_000);

    fn new_list(name: &str, apps: &[&str], sites: &[&str]) -> Request {
        Request::NewList {
            name: name.into(),
            apps: apps.iter().map(|app| (*app).into()).collect(),
            sites: sites.iter().map(|site| (*site).into()).collect(),
        }
    }

    #[test]
    fn refuses_what_cant_work_and_changes_nothing() {
        // Given
        let mut state = State::default();
        let social = new_list("Social", &[], &["youtube.com"]);
        state.answer(social, NOW, &TestMac).unwrap();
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
        ];
        for (request, expected) in table {
            let before = state.clone();
            // When
            let answer = state.answer(request.clone(), NOW, &TestMac);
            // Then
            assert_eq!(answer, Err(expected), "{request:?}");
            assert_eq!(state, before, "{request:?}");
        }
    }
}
