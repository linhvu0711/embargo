//! The apps, lists and scheduled blocks of the prototype, until #7.

use super::running;
use crate::model::{App, Data, Item, Level, List, ListId, Scheduled, ScheduledId, Step};
use crate::time::TimeOfDay;

/// Bundle ID and name.
const APPS: [(&str, &str); 22] = [
    ("com.hnc.Discord", "Discord"),
    ("com.vng.zalo", "Zalo"),
    ("com.apple.MobileSMS", "Messages"),
    ("com.automattic.beeper.desktop", "Beeper"),
    ("com.apple.news", "News"),
    ("com.apple.mail", "Mail"),
    ("com.readdle.SparkDesktop", "Spark"),
    ("com.apple.TV", "TV"),
    ("com.apple.games", "Games"),
    ("com.apple.Music", "Music"),
    ("com.apple.podcasts", "Podcasts"),
    ("com.apple.Photos", "Photos"),
    ("com.apple.FaceTime", "FaceTime"),
    ("com.apple.Notes", "Notes"),
    ("com.apple.iCal", "Calendar"),
    ("md.obsidian", "Obsidian"),
    ("dev.zed.Zed", "Zed"),
    ("com.culturedcode.ThingsMac", "Things"),
    ("com.mitchellh.ghostty", "Ghostty"),
    ("com.brave.Browser", "Brave Browser"),
    ("com.apple.Safari", "Safari"),
    ("net.imput.helium", "Helium"),
];

const SOCIAL: ListId = ListId(1);
const NEWS: ListId = ListId(2);
const EVENINGS: ListId = ListId(3);

/// It runs when the sample clock starts.
pub const AFTERNOON: ScheduledId = ScheduledId(2);

pub fn apps() -> Vec<App> {
    APPS.map(|(id, name)| App {
        id: id.into(),
        name: name.into(),
        icon: None,
    })
    .into()
}

pub fn lists() -> Vec<List> {
    vec![
        list(
            SOCIAL,
            "Social",
            &["com.hnc.Discord", "com.vng.zalo", "com.apple.MobileSMS"],
            &[
                "youtube.com",
                "x.com",
                "instagram.com",
                "facebook.com",
                "reddit.com",
            ],
        ),
        list(
            NEWS,
            "News",
            &["com.apple.news"],
            &[
                "news.ycombinator.com",
                "reddit.com",
                "vnexpress.net",
                "theverge.com",
            ],
        ),
        list(
            EVENINGS,
            "Evenings",
            &["com.apple.mail", "com.readdle.SparkDesktop", "com.apple.TV"],
            &["youtube.com", "netflix.com"],
        ),
    ]
}

pub fn scheduled() -> Vec<Scheduled> {
    vec![
        scheduled_block(
            ScheduledId(1),
            "Morning work",
            SOCIAL,
            [true, true, true, true, true, false, false],
            (9, 12),
            Level::Hard,
        ),
        scheduled_block(
            AFTERNOON,
            "Afternoon focus",
            SOCIAL,
            [true, false, true, false, true, false, false],
            (13, 17),
            Level::Hard,
        ),
        scheduled_block(
            ScheduledId(3),
            "Wind-down",
            EVENINGS,
            [true; 7],
            (22, 7),
            Level::Locked,
        ),
    ]
}

/// Gives back the ID of the list.
pub fn save_list(data: &mut Data, mut list: List) -> ListId {
    if let Some(old) = data.lists.iter_mut().find(|old| old.id == list.id) {
        *old = list;
        return old.id;
    }
    let last = data.lists.iter().map(|list| list.id.0).max();
    let id = ListId(last.unwrap_or(0) + 1);
    list.id = id;
    data.lists.push(list);
    id
}

pub fn save_block(data: &mut Data, mut block: Scheduled) {
    let Some(old) = data.scheduled.iter_mut().find(|old| old.id == block.id) else {
        let last = data.scheduled.iter().map(|block| block.id.0).max();
        block.id = ScheduledId(last.unwrap_or(0) + 1);
        let id = block.id;
        data.scheduled.push(block);
        return running::start_due(data, id);
    };
    let id = old.id;
    let times = |block: &Scheduled| (block.start.0, block.end.0, block.days);
    let moved = times(old) != times(&block);
    *old = block;
    let run = data
        .running
        .iter_mut()
        .find(|run| run.scheduled == Some(id));
    match run {
        Some(run) => {
            run.name.clone_from(&old.name);
            run.list = old.list;
            run.level = old.level;
            run.end = old.span(run.start.day()).until;
            if run.level == Level::Locked {
                run.step = Step::Running;
                run.on_break = None;
            }
        }
        None if moved => running::start_due(data, id),
        None => (),
    }
}

/// The blocks that run with it stop too.
pub fn delete_list(data: &mut Data, id: ListId) {
    data.lists.retain(|list| list.id != id);
    data.running.retain(|run| run.list != id);
}

/// The block it started stops too.
pub fn delete_block(data: &mut Data, id: ScheduledId) {
    data.scheduled.retain(|block| block.id != id);
    data.running.retain(|run| run.scheduled != Some(id));
}

/// Off also stops the block it started.
pub fn switch(data: &mut Data, id: ScheduledId) {
    let Some(block) = data.scheduled.iter_mut().find(|block| block.id == id) else {
        return;
    };
    block.on = !block.on;
    if block.on {
        running::start_due(data, id);
    } else {
        data.running.retain(|run| run.scheduled != Some(id));
    }
}

fn list(id: ListId, name: &str, apps: &[&str], sites: &[&str]) -> List {
    let apps = apps.iter().map(|id| Item::App((*id).into()));
    let sites = sites.iter().map(|address| Item::Site((*address).into()));
    List {
        id,
        name: name.into(),
        items: apps.chain(sites).collect(),
    }
}

/// `hours` are when it starts and ends.
fn scheduled_block(
    id: ScheduledId,
    name: &str,
    list: ListId,
    days: [bool; 7],
    hours: (u16, u16),
    level: Level,
) -> Scheduled {
    Scheduled {
        id,
        name: name.into(),
        list,
        days,
        start: TimeOfDay(hours.0 * 60),
        end: TimeOfDay(hours.1 * 60),
        level,
        on: true,
    }
}
