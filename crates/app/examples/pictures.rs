//! Every screen in one fixed state each, for `scripts/pictures.sh`. The data
//! is the prototype's, and stays when the app's sample data goes.

use embargo_app::model::{App, Data, Item, Level, List, ListId, Scheduled, ScheduledId};
use embargo_app::time::TimeOfDay;
use embargo_app::window::{self, Page, Window};
use rune::AppSpec;

/// A name, which `docs/prototype/states.js` has too, and how to get there.
type Scene = (&'static str, fn(&mut Window));

static SCENES: &[Scene] = &[
    ("lists", |window| window.page = Page::Lists),
    ("lists-empty", |window| {
        window.data.lists.clear();
        window.data.scheduled.clear();
        window.page = Page::Lists;
    }),
    ("settings", |window| window.page = Page::Settings),
];

fn main() {
    let spec = AppSpec {
        scenes: SCENES,
        ..window::spec()
    };
    spec.with_init(|| Window::new(data(), None)).run();
}

fn data() -> Data {
    let apps = ["Discord", "Zalo", "Messages", "News", "Mail", "Spark", "TV"];
    Data {
        lists: vec![
            list(
                1,
                "Social",
                "Discord Zalo Messages youtube.com x.com instagram.com facebook.com reddit.com",
            ),
            list(
                2,
                "News",
                "News news.ycombinator.com reddit.com vnexpress.net theverge.com",
            ),
            list(3, "Evenings", "Mail Spark TV youtube.com netflix.com"),
        ],
        scheduled: vec![
            scheduled(1, "Morning work", 1, &[0, 1, 2, 3, 4], 9, 12, Level::Hard),
            scheduled(2, "Afternoon focus", 1, &[0, 2, 4], 13, 17, Level::Hard),
            scheduled(
                3,
                "Wind-down",
                3,
                &[0, 1, 2, 3, 4, 5, 6],
                22,
                7,
                Level::Locked,
            ),
        ],
        apps: apps
            .map(|name| App {
                id: name.into(),
                name: name.into(),
                icon: None,
            })
            .into(),
    }
}

/// An item with a dot in it is a site.
fn list(id: u32, name: &str, items: &str) -> List {
    let item = |word: &str| {
        if word.contains('.') {
            Item::Site(word.into())
        } else {
            Item::App(word.into())
        }
    };
    List {
        id: ListId(id),
        name: name.into(),
        items: items.split(' ').map(item).collect(),
    }
}

fn scheduled(
    id: u32,
    name: &str,
    list: u32,
    days: &[usize],
    start: u16,
    end: u16,
    level: Level,
) -> Scheduled {
    Scheduled {
        id: ScheduledId(id),
        name: name.into(),
        list: ListId(list),
        days: std::array::from_fn(|day| days.contains(&day)),
        start: TimeOfDay(start * 60),
        end: TimeOfDay(end * 60),
        level,
        on: true,
    }
}
