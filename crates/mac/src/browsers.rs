//! Watches the tabs of each running browser and swaps the blocked ones for
//! the block page.
//!
//! A page address stays in this memory: no log line and no error holds one.

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use embargo_core::Blocklist;
use objc2::rc::autoreleasepool;

use crate::apple_events::{Code, Descriptor, Failure, Permission, Target};
use crate::block_page::BlockPage;

const ROUND_IN_FRONT: Duration = Duration::from_millis(150);
const ROUND_BEHIND: Duration = Duration::from_secs(1);
const EVENT_LIMIT: Duration = Duration::from_secs(2);

/// How long a browser gets to load the block page before it is told again.
const LOAD_TIME: Duration = Duration::from_secs(1);

/// A browser that Embargo knows.
pub struct Browser {
    pub bundle_id: &'static str,
    pub name: &'static str,
    pub tabs: Tabs,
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
        bundle_id: "com.ardia.browser",
        name: "Ardia",
        tabs: Tabs::Can {
            tab: *b"DiaT",
            address: *b"URL ",
        },
    },
    Browser {
        bundle_id: "org.mozilla.firefox",
        name: "Firefox",
        tabs: Tabs::Cannot,
    },
];

/// One running browser. Its thread ends once the app watcher drops this.
pub(crate) struct Watched {
    in_front: AtomicBool,
}

impl Watched {
    pub(crate) fn start(
        browser: &'static Browser,
        pid: i32,
        list: Arc<Blocklist>,
        page: BlockPage,
    ) -> io::Result<Arc<Watched>> {
        let watched = Arc::new(Watched {
            in_front: AtomicBool::new(true),
        });
        let watching = Arc::downgrade(&watched);
        thread::Builder::new()
            .name(browser.name.into())
            .spawn(move || watch(browser, pid, list, page, watching))?;
        Ok(watched)
    }

    pub(crate) fn set_in_front(&self, in_front: bool) {
        self.in_front.store(in_front, Ordering::Relaxed);
    }
}

fn watch(
    browser: &'static Browser,
    pid: i32,
    list: Arc<Blocklist>,
    page: BlockPage,
    watching: Weak<Watched>,
) {
    let Tabs::Can { tab, address } = browser.tabs else {
        return;
    };
    let mut watcher = Watcher {
        target: Target::process(pid),
        tab,
        address,
        list,
        page,
        swapped: HashMap::new(),
    };
    while let Some(watched) = watching.upgrade() {
        autoreleasepool(|_| watcher.round());
        let round = if watched.in_front.load(Ordering::Relaxed) {
            ROUND_IN_FRONT
        } else {
            ROUND_BEHIND
        };
        drop(watched);
        thread::sleep(round);
    }
}

struct Watcher {
    target: Target,
    tab: Code,
    address: Code,
    list: Arc<Blocklist>,
    page: BlockPage,
    /// When each address was swapped, while a tab still shows it.
    swapped: HashMap<String, Instant>,
}

impl Watcher {
    fn round(&mut self) {
        if self.target.permission(true) != Permission::Allowed {
            return;
        }
        let Ok(open) = self.open_addresses() else {
            return;
        };
        self.swapped.retain(|address, _| open.contains(address));
        for address in &open {
            if let Some(site) = self.list.site(address)
                && self
                    .swapped
                    .get(address)
                    .is_none_or(|at| at.elapsed() >= LOAD_TIME)
                && self.swap(address, site).is_ok()
            {
                self.swapped.insert(address.clone(), Instant::now());
            }
        }
    }

    fn open_addresses(&self) -> Result<Vec<String>, Failure> {
        let addresses = Descriptor::windows().every(self.tab).property(self.address);
        let answer = self.target.get(&addresses, EVENT_LIMIT)?;
        Ok(answer.map(|list| list.texts()).unwrap_or_default())
    }

    /// The browser itself finds the tabs that still show the address, so a tab
    /// that moved on since the last question is left alone.
    fn swap(&self, address: &str, site: &str) -> Result<(), Failure> {
        let tabs = Descriptor::windows().every_whose(self.tab, self.address, address);
        let block_page = Descriptor::text(&self.page.address_for(site));
        self.target
            .set(&tabs.property(self.address), &block_page, EVENT_LIMIT)
    }
}
