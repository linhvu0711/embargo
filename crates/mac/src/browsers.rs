//! Watches the tabs of each running browser and swaps the blocked ones for
//! the block page.
//!
//! A page address stays in this memory: no log line and no error holds one.

use std::collections::HashMap;
use std::io;
use std::mem;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use embargo_core::{Answer, Watch, Why};
use objc2::rc::autoreleasepool;
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

use crate::Shared;
use crate::apple_events::{Code, Descriptor, Failure, Permission, Target};
use crate::block_page::{BlockPage, Swapped};
use crate::permits;
use crate::system::by_id;
use crate::wake::Wake;

const ROUND_IN_FRONT: Duration = Duration::from_millis(150);
const ROUND_BEHIND: Duration = Duration::from_secs(1);

/// With no key, click or move of the mouse for this long, the browser in
/// front is asked as rarely as one behind.
const AT_WORK: Duration = Duration::from_secs(3);

const EVENT_LIMIT: Duration = Duration::from_secs(2);

/// How long a browser gets to load the block page before it is told again.
const LOAD_TIME: Duration = Duration::from_secs(1);

/// A browser that Embargo knows.
pub struct Browser {
    pub bundle_id: &'static str,
    pub name: &'static str,
    pub tabs: Tabs,
}

impl Browser {
    pub fn is_installed(&self) -> bool {
        autoreleasepool(|_| by_id(self.bundle_id).is_some())
    }
}

/// Can the browser tell which pages are open?
pub enum Tabs {
    /// The browser's own codes for a tab and for the tab's address.
    Can {
        tab: Code,
        address: Code,
    },
    Cannot,
}

const CHROMIUM: Tabs = Tabs::Can {
    tab: *b"CrTb",
    address: *b"URL ",
};

pub static BROWSERS: &[Browser] = &[
    Browser {
        bundle_id: "com.apple.Safari",
        name: "Safari",
        tabs: Tabs::Can {
            tab: *b"bTab",
            address: *b"pURL",
        },
    },
    Browser {
        bundle_id: "com.google.Chrome",
        name: "Chrome",
        tabs: CHROMIUM,
    },
    Browser {
        bundle_id: "com.brave.Browser",
        name: "Brave",
        tabs: CHROMIUM,
    },
    Browser {
        bundle_id: "com.microsoft.edgemac",
        name: "Edge",
        tabs: CHROMIUM,
    },
    Browser {
        bundle_id: "com.operasoftware.Opera",
        name: "Opera",
        tabs: Tabs::Can {
            tab: *b"OpTb",
            address: *b"URL ",
        },
    },
    Browser {
        bundle_id: "com.vivaldi.Vivaldi",
        name: "Vivaldi",
        tabs: CHROMIUM,
    },
    Browser {
        bundle_id: "company.thebrowser.Browser",
        name: "Arc",
        tabs: Tabs::Cannot,
    },
    Browser {
        bundle_id: "net.imput.helium",
        name: "Helium",
        tabs: CHROMIUM,
    },
    Browser {
        bundle_id: "org.mozilla.firefox",
        name: "Firefox",
        tabs: Tabs::Cannot,
    },
];

/// macOS asks the person about one browser at a time.
pub(crate) static ASKING: Mutex<()> = Mutex::new(());

/// What the app watcher must do with a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    Free,
    /// Hide it with no block screen, so that macOS's question stays in view.
    WhileAsking,
    Blocked(Why),
}

/// One running browser. Its thread ends once the app watcher drops this.
pub(crate) struct Watched {
    in_front: AtomicBool,
    hold: Mutex<Hold>,
    wake: Arc<Wake>,
}

impl Watched {
    pub(crate) fn start(
        browser: &'static Browser,
        pid: i32,
        held: Shared,
        page: BlockPage,
        wake: Arc<Wake>,
    ) -> io::Result<Arc<Watched>> {
        let watched = Arc::new(Watched {
            in_front: AtomicBool::new(true),
            hold: Mutex::new(Hold::Free),
            wake: wake.clone(),
        });
        let watching = Arc::downgrade(&watched);
        thread::Builder::new()
            .name(browser.name.into())
            .spawn(move || {
                let watcher = Watcher {
                    browser,
                    target: Target::process(pid),
                    allowed: false,
                    held,
                    page,
                    swapped: HashMap::new(),
                    started: Instant::now(),
                    watch: Watch::default(),
                };
                watcher.run(watching, &wake);
            })?;
        Ok(watched)
    }

    pub(crate) fn set_in_front(&self, in_front: bool) {
        let was_in_front = self.in_front.swap(in_front, Ordering::Relaxed);
        if in_front && !was_in_front {
            self.wake.news();
        }
    }

    pub(crate) fn hold(&self) -> Hold {
        *self.hold.lock().unwrap()
    }

    fn set_hold(&self, hold: Hold) {
        let was = mem::replace(&mut *self.hold.lock().unwrap(), hold);
        if was != hold {
            self.wake.news();
        }
    }
}

/// Ends soon while a person is at work, and at news.
fn sleep_in_front(wake: &Wake, seen: &mut u64) {
    let (start, before) = (Instant::now(), *seen);
    while *seen == before && start.elapsed() < ROUND_BEHIND {
        wake.sleep(seen, Some(ROUND_IN_FRONT));
        if seconds_since_input() < AT_WORK.as_secs_f64() {
            return;
        }
    }
}

/// macOS tells this with no permission: when, and not what.
fn seconds_since_input() -> f64 {
    // `kCGAnyInputEventType`, which the crate has no name for.
    let any = CGEventType(!0);
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, any)
}

struct Watcher {
    browser: &'static Browser,
    target: Target,
    allowed: bool,
    held: Shared,
    page: BlockPage,
    /// When each address was swapped, while a tab still shows it.
    swapped: HashMap<String, Instant>,
    started: Instant,
    watch: Watch,
}

impl Watcher {
    fn run(mut self, watching: Weak<Watched>, wake: &Wake) {
        let mut seen = 0;
        while let Some(watched) = watching.upgrade() {
            if let Some(answer) = autoreleasepool(|_| self.ask(&watched)) {
                let why = self.watch.hear(answer, self.started.elapsed());
                watched.set_hold(why.map_or(Hold::Free, Hold::Blocked));
            }
            let in_front = watched.in_front.load(Ordering::Relaxed);
            drop(watched);
            if in_front {
                sleep_in_front(wake, &mut seen);
            } else {
                wake.sleep(&mut seen, Some(ROUND_BEHIND));
            }
        }
    }

    /// `None` when there is nobody to answer yet.
    fn ask(&mut self, watched: &Watched) -> Option<Answer> {
        let Tabs::Can { tab, address } = self.browser.tabs else {
            return Some(Answer::CantSay);
        };
        if !self.allowed {
            match self.permission(watched) {
                Permission::Allowed => self.allowed = true,
                Permission::Refused => return Some(Answer::Refused),
                Permission::NotAsked | Permission::Gone => return None,
            }
        }
        match self.swap_blocked(tab, address) {
            Ok(answer) => Some(answer),
            Err(Failure::TooSlow) => Some(Answer::TooSlow),
            Err(Failure::Refused) => {
                self.allowed = false;
                Some(Answer::Refused)
            }
            Err(Failure::Gone) => None,
            Err(Failure::Other(_)) => Some(Answer::Broken),
        }
    }

    fn permission(&self, watched: &Watched) -> Permission {
        match self.target.permission(false) {
            Permission::NotAsked => {
                watched.set_hold(Hold::WhileAsking);
                let _one_question = ASKING.lock().unwrap();
                self.target.permission(true);
                permits::read(self.browser)
            }
            known => known,
        }
    }

    fn swap_blocked(&mut self, tab: Code, address: Code) -> Result<Answer, Failure> {
        let addresses = Descriptor::windows().every(tab).property(address);
        let open = self.target.get(&addresses, EVENT_LIMIT)?;
        let open = open.map(|list| list.texts()).unwrap_or_default();
        self.swapped.retain(|page, _| open.contains(page));
        let mut answer = Answer::Clean;
        for page in &open {
            // Read only now: the block may have ended while the browser was
            // answering.
            let held = self.held.lock().unwrap().clone();
            let Some(site) = held.site(page) else {
                continue;
            };
            answer = Answer::Blocked;
            let loading = |at: &Instant| at.elapsed() < LOAD_TIME;
            if self.swapped.get(page).is_some_and(loading) {
                continue;
            }
            // The browser itself finds the tabs that still show the page, so
            // a tab that moved on since the question is left alone. The next
            // round sees a swap that failed.
            let tabs = Descriptor::windows().every_whose(tab, address, page);
            let block_page = self.page.address_for(Swapped {
                site: site.into(),
                address: page.clone(),
            });
            let block_page = Descriptor::text(&block_page);
            let swap = self
                .target
                .set(&tabs.property(address), &block_page, EVENT_LIMIT);
            if swap.is_ok() {
                self.swapped.insert(page.clone(), Instant::now());
            }
        }
        Ok(answer)
    }
}
