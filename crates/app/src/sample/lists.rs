//! The apps, lists and scheduled blocks of the prototype, until #7.

use crate::model::{App, Item, Level, List, ListId, Scheduled, ScheduledId};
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

pub const SOCIAL: ListId = ListId(1);
const NEWS: ListId = ListId(2);
const EVENINGS: ListId = ListId(3);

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
            1,
            "Morning work",
            SOCIAL,
            [true, true, true, true, true, false, false],
            (9, 12),
            Level::Hard,
        ),
        scheduled_block(
            2,
            "Afternoon focus",
            SOCIAL,
            [true, false, true, false, true, false, false],
            (13, 17),
            Level::Hard,
        ),
        scheduled_block(3, "Wind-down", EVENINGS, [true; 7], (22, 7), Level::Locked),
    ]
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
    id: u32,
    name: &str,
    list: ListId,
    days: [bool; 7],
    hours: (u16, u16),
    level: Level,
) -> Scheduled {
    Scheduled {
        id: ScheduledId(id),
        name: name.into(),
        list,
        days,
        start: TimeOfDay(hours.0 * 60),
        end: TimeOfDay(hours.1 * 60),
        level,
        on: true,
    }
}
