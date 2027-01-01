//! All that Embargo knows, and the one place where it changes.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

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
                self.setup.lists.push(list.clone());
                Ok(Reply::List(list))
            }
        }
    }
}

impl Setup {
    fn new_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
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

/// Names that differ only in case are the same name.
fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

fn find_apps(typed: &[String], mac: &dyn Mac) -> Result<Vec<App>, Refusal> {
    let find = |text: &String| {
        mac.find_app(text)
            .ok_or_else(|| Refusal::NoSuchApp(text.clone()))
    };
    typed.iter().map(find).collect()
}

fn read_sites(typed: &[String]) -> Result<Vec<Site>, Refusal> {
    typed.iter().map(|text| text.parse()).collect()
}
