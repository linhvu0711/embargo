//! Every screen in one fixed state each, for `scripts/pictures.sh`. The data
//! is the prototype's.
//!
//! pictures --list
//!     The name of each picture.
//! pictures <name> <light|dark> <folder>
//!     Writes the picture in the folder, as a PNG or, for the block page, as
//!     HTML. Prints the file's name, and the width and height it has beside the
//!     prototype.
//! pictures --block-page <folder>
//!     For `scripts/check-browsers.sh`: writes `page.html`, the block page as
//!     Embargo serves it, and `state.json`, what it shows in `page-hard`.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;
use std::{fs, io};

use embargo_app::acts::Acts;
use embargo_app::command::{Change, Command};
use embargo_app::dialogs::Dialog;
use embargo_app::guide::AiApp;
use embargo_app::menu::{self, Menu};
use embargo_app::model::{self, Asked, Data, Item, List, Running, Scheduled, Span, Step};
use embargo_app::page;
use embargo_app::permits::{Browser, Sight};
use embargo_app::screen::{self, Screen, Shown};
use embargo_app::search::Search;
use embargo_app::time::{Moment, TimeOfDay};
use embargo_app::window::{self, Page, Sheet, Updates, Window};
use embargo_core::{
    BlockId, Day, Failed, FirstRun, FirstStep, Held, Holding, Hours, Level, ListHold, ListId,
    PASS_AGAIN, Refusal, ScheduledHold, ScheduledId, Timestamp, Update, When, Why,
};
use rune::{App, AppSpec, TextEdit};

/// A name, which `docs/prototype/states.js` has too, and how to get there.
type Scene<S> = (&'static str, fn(&mut S));

/// The block page and the block screen stand in a window as large as the app's.
const WINDOW: (f32, f32) = (920.0, 760.0);
/// The menu opens on a display of this size, in a panel of its own.
const MENU_DISPLAY: (f32, f32) = (1280.0, 814.0);
const MENU_PANEL: (f32, f32) = (458.0, 835.0);

static SCENES: &[Scene<Window>] = &[
    ("easy", |window| social(window, Level::Easy)),
    ("hard", focus),
    ("locked", |window| social(window, Level::Locked)),
    ("pass-used", |window| {
        social(window, Level::Locked);
        window.data.pass = false;
    }),
    ("wait-break", |window| wait(focus, window, Asked::Break)),
    ("ready-break", |window| ready(focus, window, Asked::Break)),
    ("wait-stop", |window| wait(focus, window, Asked::Stop)),
    ("ready-stop", |window| ready(focus, window, Asked::Stop)),
    ("break-easy", |window| {
        social(window, Level::Easy);
        on_break(window);
    }),
    ("break-hard", focus_on_break),
    ("break-wait-stop", |window| {
        wait(focus_on_break, window, Asked::Stop);
    }),
    ("break-ready-stop", |window| {
        ready(focus_on_break, window, Asked::Stop);
    }),
    ("two", two),
    ("three", three),
    ("rows-wait-break", |window| {
        wait(three, window, Asked::Break)
    }),
    ("rows-ready-break", |window| {
        ready(three, window, Asked::Break)
    }),
    ("rows-wait-stop", |window| wait(three, window, Asked::Stop)),
    ("rows-ready-stop", |window| {
        ready(three, window, Asked::Stop)
    }),
    ("rows-break-hard", three_on_break),
    ("rows-break-wait-stop", |window| {
        wait(three_on_break, window, Asked::Stop);
    }),
    ("rows-break-ready-stop", |window| {
        ready(three_on_break, window, Asked::Stop);
    }),
    ("rows-break-easy", |window| {
        two(window);
        let now = window.data.now;
        window.data.running[1].on_break = Some(Span {
            from: now,
            until: now + 5 * 60,
        });
    }),
    ("rows-pass-used", |window| {
        three(window);
        window.data.pass = false;
    }),
    ("refused", |window| {
        focus(window);
        let words = Refusal::NotSaved.to_string();
        window.data.running[0].refused = Some(words);
    }),
    ("idle", |_| ()),
    ("idle-locked", |window| {
        window.quick.minutes = 120;
        window.quick.level = Level::Locked;
    }),
    ("nothing", nothing),
    ("lists", |window| window.page = Page::Lists),
    ("lists-empty", |window| {
        nothing(window);
        window.page = Page::Lists;
    }),
    ("settings", |window| updates(window, Update::UpToDate)),
    ("settings-installed", |window| {
        updates(window, Update::UpToDate);
        window.command = Command::Installed;
    }),
    ("settings-failed", |window| {
        updates(window, Update::UpToDate);
        window.command = Command::Failed(Change::Install, String::new());
    }),
    ("settings-not-removed", |window| {
        updates(window, Update::UpToDate);
        window.command = Command::Failed(Change::Remove, String::new());
    }),
    ("settings-strict", |window| {
        focus(window);
        updates(window, Update::UpToDate);
    }),
    ("settings-stays-closed", |window| {
        updates(window, Update::UpToDate);
        window.data.come_back = false;
    }),
    ("settings-login", |window| {
        updates(window, Update::UpToDate);
        window.permits.stopped = true;
    }),
    ("settings-notices", |window| {
        updates(window, Update::UpToDate);
        window.permits.no_notices = true;
    }),
    ("settings-browser", |window| {
        updates(window, Update::UpToDate);
        window.permits.browsers = vec![permit("Brave", Sight::NotAsked)];
    }),
    ("settings-browser-refused", |window| {
        updates(window, Update::UpToDate);
        window.permits.browsers = vec![permit("Brave", Sight::Refused)];
    }),
    ("first-list", first_run),
    ("first-none", |window| {
        first_run(window);
        let first = window.data.first_run.as_mut().unwrap();
        first.left_out = FIRST_APPS
            .iter()
            .map(|(id, _)| *id)
            .chain(FIRST_SITES)
            .map(Into::into)
            .collect();
    }),
    ("first-no-name", |window| {
        first_run(window);
        window.first_name = TextEdit::new("");
    }),
    ("first-search", |window| {
        first_run(window);
        type_in(&mut window.first_search, "vn");
    }),
    ("first-added", |window| {
        first_run(window);
        let first = window.data.first_run.as_mut().unwrap();
        first.added_sites = vec!["vnexpress.net".into()];
    }),
    ("first-browsers", |window| {
        first_browsers(window, Sight::NotAsked, Sight::NotAsked)
    }),
    ("first-browsers-allowed", |window| {
        first_browsers(window, Sight::Allowed, Sight::Allowed);
    }),
    ("first-browsers-refused", |window| {
        first_browsers(window, Sight::Refused, Sight::NotAsked);
    }),
    ("guide", |window| guide(window, AiApp::ClaudeCode)),
    ("guide-codex", |window| guide(window, AiApp::Codex)),
    ("guide-other", |window| guide(window, AiApp::Other)),
    ("guide-copied", |window| {
        guide(window, AiApp::ClaudeCode);
        window.copied = Some(Instant::now());
    }),
    ("updates-checking", |window| {
        updates(window, Update::Checking)
    }),
    ("updates-waiting", |window| {
        focus(window);
        let until = When {
            at: Timestamp(0),
            days_ahead: 0,
            day: Day::Wednesday,
            time: "17:00".parse().unwrap(),
        };
        updates(window, ready_to_install(Some(until)));
    }),
    ("updates-failed", |window| {
        updates(window, Update::Failed(Failed::Download("1.2".into())));
    }),
    ("updates-ready", |window| {
        updates(window, ready_to_install(None))
    }),
    ("updates-unknown", |window| updates(window, Update::Unknown)),
    ("start", Window::open_start),
    ("start-other", Window::open_own_length),
    ("start-bad-length", |window| {
        window.open_own_length();
        if let Some(Sheet::Start(form)) = window.sheet_mut() {
            form.hours = TextEdit::new("25");
        }
    }),
    ("start-no-lists", |window| {
        nothing(window);
        window.open_start();
    }),
    ("list-menu", |window| {
        window.open_start();
        window.list_menu = true;
    }),
    ("block-new", |window| window.open_block(None)),
    ("block-new-no-lists", |window| {
        nothing(window);
        window.open_block(None);
    }),
    ("block-edit", |window| {
        window.open_block(Some(ScheduledId(1)))
    }),
    ("block-edit-held", |window| {
        focus(window);
        window.open_block(Some(ScheduledId(2)));
    }),
    ("block-bad-time", |window| {
        times(window, ScheduledId(1), "25:00", "12:00");
    }),
    ("block-same-time", |window| {
        times(window, ScheduledId(1), "09:00", "9");
    }),
    ("block-sooner", |window| {
        focus(window);
        times(window, ScheduledId(2), "13:00", "16:30");
    }),
    ("block-later", |window| {
        focus(window);
        times(window, ScheduledId(2), "13:30", "17:00");
    }),
    ("block-night", |window| {
        times(window, ScheduledId(1), "22:00", "07:00");
        if let Some(Sheet::Block(form)) = window.sheet_mut() {
            form.days = [true, false, false, false, false, false, false];
        }
    }),
    ("block-no-day", |window| {
        window.open_block(Some(ScheduledId(1)));
        if let Some(Sheet::Block(form)) = window.sheet_mut() {
            form.days = [false; 7];
        }
    }),
    ("list-new", |window| window.open_list(None)),
    ("list-edit", |window| window.open_list(Some(ListId(1)))),
    ("list-one", |window| {
        items(window, &["youtube.com"]);
    }),
    ("list-many", |window| items(window, &MANY)),
    ("list-edit-held", |window| {
        focus(window);
        window.open_list(Some(ListId(1)));
    }),
    ("search", |window| search(window, "ne")),
    ("search-site", |window| {
        search(window, "https://github.com/rust")
    }),
    ("search-had", |window| search(window, "zalo")),
    ("search-nothing", |window| search(window, "qq")),
    ("search-never", |window| search(window, "finder")),
    ("apps-loading", |window| {
        search(window, "");
        window.data.looking = true;
        for app in &mut window.data.apps {
            app.here = false;
        }
    }),
    ("pass", |window| {
        social(window, Level::Locked);
        window.dialog = Some(Dialog::Pass(BlockId(1)));
    }),
    ("discard", |window| {
        window.open_list(Some(ListId(2)));
        if let Some(Sheet::List(form)) = window.sheet_mut() {
            form.name = TextEdit::new("News sites");
        }
        window.dialog = Some(Dialog::Discard);
    }),
    ("delete-block", |window| {
        window.open_block(Some(ScheduledId(1)));
        window.ask_to_delete();
    }),
    ("delete-list", |window| {
        window.open_list(Some(ListId(2)));
        window.ask_to_delete();
    }),
    ("list-in-use", |window| {
        window.open_list(Some(ListId(1)));
        window.ask_to_delete();
    }),
    ("list-in-use-once", |window| {
        window.open_list(Some(ListId(3)));
        window.ask_to_delete();
    }),
];

static MENU_SCENES: &[Scene<Menu>] = &[
    ("menu-idle", |_| ()),
    ("menu-one", focus),
    ("menu-many", three),
    ("menu-form", |menu| {
        focus(menu);
        menu.form = true;
    }),
    ("menu-pass", |menu| {
        social(menu, Level::Locked);
        menu.pass = Some(BlockId(1));
    }),
    ("menu-empty", nothing),
    ("menu-locked", |menu| social(menu, Level::Locked)),
];

/// The block page for `youtube.com`, or for `reddit.com` when two blocks run.
static PAGE_SCENES: &[Scene<Menu>] = &[
    ("page-easy", |screen| social(screen, Level::Easy)),
    ("page-hard", focus),
    ("page-locked", |screen| social(screen, Level::Locked)),
    ("page-wait", |screen| wait(focus, screen, Asked::Break)),
    ("page-ready", |screen| ready(focus, screen, Asked::Break)),
    ("page-two", two),
    ("page-break", focus_on_break),
];

/// The block screen, of Discord or of a browser.
static SCREEN_SCENES: &[Scene<Screen>] = &[
    ("screen-easy", |screen| social(screen, Level::Easy)),
    ("screen-hard", focus),
    ("screen-locked", |screen| social(screen, Level::Locked)),
    ("screen-wait", |screen| wait(focus, screen, Asked::Break)),
    ("screen-ready", |screen| ready(focus, screen, Asked::Break)),
    ("screen-two", |screen| browser(two, screen)),
    ("screen-three", |screen| browser(three, screen)),
    ("screen-over", |_| ()),
    ("screen-cover", |screen| {
        focus(screen);
        screen.shown.covers = true;
    }),
    ("screen-browser", |screen| browser(focus, screen)),
];

/// The block page as a file, which asks nobody: each answer is this state,
/// no news comes after it, and its clock stands still.
fn page(name: &str) -> Option<String> {
    let mut screen = Menu::new(data());
    apply(PAGE_SCENES, name, &mut screen).then(|| {
        let state = state(&screen.data);
        let answer = format!(
            "<script>Date.now = () => 0; fetch = async (path) => \
             path.includes('/state/') ? new Promise(() => {{}}) : \
             new Response(`{state}`, {{ headers: {{ News: 0 }} }})</script>"
        );
        let html = page::HTML.replace("/SECRET/font", "font.ttf");
        html.replacen("<script", &format!("{answer}<script"), 1)
    })
}

/// What the block page shows.
fn state(data: &Data) -> String {
    let site = if data.running.len() > 1 {
        "reddit.com"
    } else {
        "youtube.com"
    };
    page::of_holding(data, &holding(data), site).to_string()
}

/// Each running block has the app or the site.
fn holding(data: &Data) -> Holding {
    let blocks = data.running.iter();
    Holding::new(blocks.map(|run| (run.id, run.on_break.is_some())))
}

/// Says if the name is one of these scenes.
fn apply<S>(scenes: &[Scene<S>], name: &str, screen: &mut S) -> bool {
    let scene = scenes.iter().find(|(known, _)| *known == name);
    if let Some((_, scene)) = scene {
        scene(screen);
    }
    scene.is_some()
}

fn names() -> impl Iterator<Item = &'static str> {
    let windows = SCENES.iter().map(|(name, _)| *name);
    let menus = MENU_SCENES.iter().map(|(name, _)| *name);
    let screens = SCREEN_SCENES.iter().map(|(name, _)| *name);
    let pages = PAGE_SCENES.iter().map(|(name, _)| *name);
    windows.chain(menus).chain(screens).chain(pages)
}

fn main() -> io::Result<ExitCode> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["--list"] => names().for_each(|name| println!("{name}")),
        [name, theme @ ("light" | "dark"), folder] if names().any(|known| known == name) => {
            picture(name, theme, Path::new(folder))?;
        }
        ["--block-page", folder] => block_page(Path::new(folder))?,
        _ => {
            eprintln!(
                "usage: pictures --list | <name> <light|dark> <folder> | --block-page <folder>"
            );
            return Ok(ExitCode::from(64));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn block_page(folder: &Path) -> io::Result<()> {
    let mut screen = Menu::new(data());
    focus(&mut screen);
    fs::write(folder.join("page.html"), page::HTML)?;
    fs::write(folder.join("state.json"), state(&screen.data))
}

fn picture(name: &str, theme: &str, folder: &Path) -> io::Result<()> {
    let say = |file: &str, (width, height): (f32, f32)| println!("{file} {width} {height}");
    if let Some(html) = page(name) {
        let file = format!("{name}-{theme}.html");
        fs::write(folder.join(&file), html)?;
        say(&file, WINDOW);
        return Ok(());
    }
    let discord = Shown {
        app: "Discord".into(),
        id: "Discord".into(),
        why: Why::App,
        covers: false,
    };
    let mut window = Window::new(data());
    let mut menu = Menu::new(data());
    let mut screen = Screen::new(data(), discord, Holding::new([]));
    let (overlay, size, shown) = if apply(SCENES, name, &mut window) {
        (None, window.size(), window.size())
    } else if apply(MENU_SCENES, name, &mut menu) {
        (Some("menu"), MENU_DISPLAY, MENU_PANEL)
    } else {
        apply(SCREEN_SCENES, name, &mut screen);
        screen.holding = holding(screen.data());
        (Some("screen"), WINDOW, WINDOW)
    };
    let file = format!("{name}-{theme}.png");
    let mut arguments = vec![
        "--snap".into(),
        folder.join(&file).display().to_string(),
        "--size".into(),
        format!("{}x{}", size.0, size.1),
        "--theme".into(),
        theme.into(),
        "--scale".into(),
        "2".into(),
        "--settle".into(),
    ];
    arguments.extend(
        overlay
            .into_iter()
            .flat_map(|name| ["--window".into(), name.into()]),
    );
    say(&file, shown);

    let spec = AppSpec {
        poll: None,
        ..window::spec()
    };
    let mut app = App::new(spec).args(arguments).init(|| window);
    app.overlay(menu::spec(), menu);
    app.overlay(screen::spec(), screen);
    app.run();
    Ok(())
}

/// The Settings page of Embargo 1.1.
fn updates(window: &mut Window, state: Update) {
    window.page = Page::Settings;
    window.updates = Updates {
        version: "1.1",
        automatic: true,
        state,
    };
}

const FIRST_APPS: [(&str, &str); 4] = [
    ("com.hnc.Discord", "Discord"),
    ("com.vng.zalo", "Zalo"),
    ("com.apple.MobileSMS", "Messages"),
    ("com.automattic.beeper.desktop", "Beeper"),
];
const FIRST_SITES: [&str; 6] = [
    "youtube.com",
    "x.com",
    "instagram.com",
    "facebook.com",
    "reddit.com",
    "tiktok.com",
];

/// A Mac with no list yet.
fn first_run(window: &mut Window) {
    nothing(window);
    window.data.apps = FIRST_APPS
        .map(|(id, name)| model::App {
            id: id.into(),
            name: name.into(),
            here: true,
        })
        .into();
    window.data.first_run = Some(FirstRun::default());
    window.first_name = TextEdit::new("Distractions");
}

/// The prototype starts with Safari allowed.
fn first_browsers(window: &mut Window, brave: Sight, helium: Sight) {
    first_run(window);
    window.data.first_run.as_mut().unwrap().step = FirstStep::Browsers;
    window.permits.browsers = vec![
        permit("Safari", Sight::Allowed),
        permit("Brave", brave),
        permit("Helium", helium),
    ];
}

fn permit(name: &str, sight: Sight) -> Browser {
    Browser {
        id: name.into(),
        name: name.into(),
        sight,
    }
}

fn ready_to_install(until: Option<When>) -> Update {
    Update::Ready {
        version: "1.2".into(),
        until,
    }
}

fn nothing<S: Acts>(screen: &mut S) {
    let data = screen.data_mut();
    data.lists.clear();
    data.scheduled.clear();
}

fn guide(window: &mut Window, app: AiApp) {
    window.page = Page::Settings;
    window.ai_app = app;
    window.open_guide();
}

/// Long names too.
const MANY: [&str; 30] = [
    "youtube.com",
    "x.com",
    "instagram.com",
    "facebook.com",
    "reddit.com",
    "tiktok.com",
    "netflix.com",
    "twitch.tv",
    "linkedin.com",
    "news.ycombinator.com",
    "theverge.com",
    "vnexpress.net",
    "threads.net",
    "pinterest.com",
    "stackoverflow.com",
    "developer.mozilla.org",
    "docs.rs",
    "the-longest-name-of-a-site-in-this-list.com",
    "bbc.com",
    "cnn.com",
    "nytimes.com",
    "theguardian.com",
    "medium.com",
    "substack.com",
    "imdb.com",
    "amazon.com",
    "ebay.com",
    "espn.com",
    "9gag.com",
    "tumblr.com",
];

/// Only these sites in the list `Social`, with its form open.
fn items(window: &mut Window, sites: &[&str]) {
    let items = sites.iter().map(|site| Item::Site((*site).into()));
    window.data.lists[0].items = items.collect();
    window.open_list(Some(ListId(1)));
}

/// These words in the form of the list `Social`.
fn search(window: &mut Window, words: &str) {
    window.open_list(Some(ListId(1)));
    if let Some(Sheet::List(form)) = window.sheet_mut() {
        type_in(&mut form.search, words);
    }
}

fn type_in(search: &mut Search, words: &str) {
    search.typed = TextEdit::new(words);
    search.typed.focused = true;
    search.found = Some(0);
}

/// These times in the form of a scheduled block.
fn times(window: &mut Window, block: ScheduledId, start: &str, end: &str) {
    window.open_block(Some(block));
    if let Some(Sheet::Block(form)) = window.sheet_mut() {
        form.start = TextEdit::new(start);
        form.end = TextEdit::new(end);
    }
}

/// The block `Social`, at 12:20:14.
fn social<S: Acts>(screen: &mut S, level: Level) {
    screen.data_mut().now = at(12, 20) + 14;
    screen.data_mut().quit_after = (level != Level::Easy).then(|| at(14, 0));
    screen.data_mut().running = vec![running(1, "Social", 1, level, at(12, 0), at(14, 0))];
    if level != Level::Easy {
        hold_list(&mut screen.data_mut().lists[0], 1, 14);
    }
}

/// The block `Afternoon focus`, at 14:36:12.
fn focus<S: Acts>(screen: &mut S) {
    screen.data_mut().quit_after = Some(at(17, 0));
    screen.data_mut().now = at(14, 36) + 12;
    screen.data_mut().running = vec![running(
        2,
        "Afternoon focus",
        1,
        Level::Hard,
        at(13, 0),
        at(17, 0),
    )];
    screen.data_mut().running[0].scheduled = Some(ScheduledId(2));
    hold_list(&mut screen.data_mut().lists[0], 2, 17);
    hold_scheduled(&mut screen.data_mut().scheduled[1], 17);
    screen.data_mut().scheduled[1].next = Some(on(2, 13, 0));
    screen.data_mut().next = Some((ScheduledId(3), at(22, 0)));
}

fn two<S: Acts>(screen: &mut S) {
    focus(screen);
    let news = running(3, "News", 2, Level::Easy, at(14, 30), at(15, 30));
    screen.data_mut().running.push(news);
}

fn three<S: Acts>(screen: &mut S) {
    two(screen);
    let evenings = running(4, "Evenings", 3, Level::Locked, at(14, 0), at(16, 0));
    screen.data_mut().running.insert(1, evenings);
    hold_list(&mut screen.data_mut().lists[2], 4, 16);
}

fn three_on_break<S: Acts>(screen: &mut S) {
    three(screen);
    on_break(screen);
}

/// Each block has sites, so each holds the browser.
fn browser(blocks: fn(&mut Screen), screen: &mut Screen) {
    blocks(screen);
    screen.shown.app = "Firefox".into();
    screen.shown.id = "Firefox".into();
    screen.shown.why = Why::CantSay;
}

/// Three seconds into a break of five minutes.
fn on_break<S: Acts>(screen: &mut S) {
    let now = screen.data_mut().now;
    screen.data_mut().running[0].on_break = Some(Span {
        from: now + -3,
        until: now + (5 * 60 - 3),
    });
}

fn focus_on_break<S: Acts>(screen: &mut S) {
    focus(screen);
    on_break(screen);
}

fn wait<S: Acts>(block: fn(&mut S), screen: &mut S, asked: Asked) {
    block(screen);
    let now = screen.data_mut().now;
    let span = Span {
        from: now,
        until: now + 30,
    };
    screen.data_mut().running[0].step = Step::Waiting(asked, span);
}

/// The wait before it took 30 seconds.
fn ready<S: Acts>(block: fn(&mut S), screen: &mut S, asked: Asked) {
    block(screen);
    let now = screen.data_mut().now + 30;
    screen.data_mut().now = now;
    let span = Span {
        from: now,
        until: now + 2 * 60,
    };
    screen.data_mut().running[0].step = Step::Ready(asked, span);
}

/// Today, when a block that holds ends.
fn until(hour: u16) -> When {
    When {
        at: Timestamp(at(hour, 0).seconds()),
        days_ahead: 0,
        day: Day::Wednesday,
        time: TimeOfDay::at_minute(hour * 60),
    }
}

fn hold_list(list: &mut List, by: u64, end: u16) {
    let mut keeps = Held::default();
    for item in &list.items {
        match item {
            Item::App(id) => keeps.apps.push(id.clone()),
            Item::Site(address) => keeps.sites.push(address.clone()),
        }
    }
    list.hold = Some(ListHold {
        by: vec![BlockId(by)],
        until: until(end),
        keeps,
    });
}

fn hold_scheduled(block: &mut Scheduled, end: u16) {
    block.hold = Some(ScheduledHold {
        until: until(end),
        list: block.list,
        days: block.days.clone(),
        hours: block.hours,
        least: block.level,
    });
}

/// On Wednesday 30 December 2026.
fn at(hour: u16, minute: u16) -> Moment {
    on(0, hour, minute)
}

/// This many days after it.
fn on(days: i64, hour: u16, minute: u16) -> Moment {
    Moment::new(20_817 + days, TimeOfDay::at_minute(hour * 60 + minute))
}

fn running(id: u64, name: &str, list: u64, level: Level, start: Moment, end: Moment) -> Running {
    Running {
        id: BlockId(id),
        name: name.into(),
        list: ListId(list),
        scheduled: None,
        level,
        start,
        end,
        pick: 5,
        wait: 30,
        step: Step::Running,
        on_break: None,
        refused: None,
    }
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
            scheduled(
                1,
                "Morning work",
                1,
                &[0, 1, 2, 3, 4],
                (9, 12),
                Level::Hard,
                on(1, 9, 0),
            ),
            scheduled(
                2,
                "Afternoon focus",
                1,
                &[0, 2, 4],
                (13, 17),
                Level::Hard,
                at(13, 0),
            ),
            scheduled(
                3,
                "Wind-down",
                3,
                &[0, 1, 2, 3, 4, 5, 6],
                (22, 7),
                Level::Locked,
                at(22, 0),
            ),
        ],
        apps: apps
            .map(|name| model::App {
                id: name.into(),
                name: name.into(),
                here: true,
            })
            .into(),
        looking: false,
        now: at(12, 55) + 20,
        running: Vec::new(),
        next: Some((ScheduledId(2), at(13, 0))),
        pass: true,
        next_pass: at(0, 0) + PASS_AGAIN,
        come_back: true,
        ..Data::default()
    }
}

/// An item with a dot in it is a site.
fn list(id: u64, name: &str, items: &str) -> List {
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
        hold: None,
    }
}

fn scheduled(
    id: u64,
    name: &str,
    list: u64,
    days: &[usize],
    (start, end): (u16, u16),
    level: Level,
    next: Moment,
) -> Scheduled {
    Scheduled {
        id: ScheduledId(id),
        name: name.into(),
        list: ListId(list),
        days: std::array::from_fn(|day| days.contains(&day))
            .try_into()
            .unwrap(),
        hours: Hours::new(
            TimeOfDay::at_minute(start * 60),
            TimeOfDay::at_minute(end * 60),
        )
        .unwrap(),
        level,
        on: true,
        next: Some(next),
        hold: None,
    }
}
