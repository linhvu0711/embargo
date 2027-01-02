//! Has macOS run the program that opens Embargo again.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;
use std::{env, fs, io};

use block2::{DynBlock, RcBlock};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::NSObject;
use objc2::{extern_class, extern_methods};
use objc2_foundation::{
    NSError, NSHomeDirectoryForUser, NSInteger, NSString, NSUserDefaults, NSUserName, ns_string,
};

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

extern_class!(
    // SAFETY: as in SMAppService.h.
    #[unsafe(super(NSObject))]
    struct SMAppService;
);

impl SMAppService {
    extern_methods!(
        // SAFETY: as in SMAppService.h.
        #[unsafe(method(agentServiceWithPlistName:))]
        fn agent(plist: &NSString) -> Retained<Self>;

        // SAFETY: as in SMAppService.h.
        #[unsafe(method(registerAndReturnError:_))]
        fn register(&self) -> Result<(), Retained<NSError>>;

        // SAFETY: as in SMAppService.h.
        #[unsafe(method(unregisterWithCompletionHandler:))]
        fn unregister(&self, done: &DynBlock<dyn Fn(*mut NSError)>);

        // SAFETY: as in SMAppService.h. The status is an NSInteger there.
        #[unsafe(method(status))]
        fn status(&self) -> NSInteger;

        // SAFETY: as in SMAppService.h.
        #[unsafe(method(openSystemSettingsLoginItems))]
        fn open_settings();
    );
}

/// From SMAppService.h.
const ENABLED: NSInteger = 1;
const REQUIRES_APPROVAL: NSInteger = 2;

const LABEL: &str = "io.github.linhvu0711.embargo.watcher";
const PROGRAM: &str = "EmbargoWatcher";

fn agent() -> Retained<SMAppService> {
    SMAppService::agent(&NSString::from_str(&format!("{LABEL}.plist")))
}

/// Call it once Embargo runs, off the main thread: macOS takes its time.
pub fn start_watcher() {
    autoreleasepool(|_| {
        // macOS starts the watcher in the person's own home folder, where it
        // would look after another Embargo than this one.
        let Some(program) = program().filter(|_| is_at_home()) else {
            return;
        };
        let agent = agent();
        // The person switched it off, and only they switch it on again.
        if agent.status() == REQUIRES_APPROVAL {
            return;
        }
        let build = NSString::from_str(&build_of(&program));
        let kept = NSUserDefaults::standardUserDefaults().stringForKey(watcher_build());
        if agent.status() == ENABLED && kept.as_deref() == Some(&*build) && run_again() {
            return;
        }
        // macOS ties the watcher to the build it was registered with.
        let registering = agent.clone();
        let register = RcBlock::new(move |_: *mut NSError| match registering.register() {
            Ok(()) => keep(&build),
            Err(error) if registering.status() == REQUIRES_APPROVAL => {
                eprintln!("The person must let Embargo open by itself: {error}");
                keep(&build);
            }
            Err(error) => eprintln!("Embargo won't open by itself: {error}"),
        });
        agent.unregister(&register);
    });
}

/// Whether the person switched Embargo off under Login Items.
pub fn is_kept_closed() -> bool {
    autoreleasepool(|_| agent().status() == REQUIRES_APPROVAL)
}

/// Opens the page of System Settings with the Login Items.
pub fn open_login_items() {
    SMAppService::open_settings();
}

fn program() -> Option<PathBuf> {
    let program = env::current_exe().ok()?.with_file_name(PROGRAM);
    program.exists().then_some(program)
}

fn is_at_home() -> bool {
    let own = NSHomeDirectoryForUser(Some(&NSUserName()));
    own.map(|own| PathBuf::from(own.to_string())) == env::home_dir()
}

/// Another one after each update, and after the person moved the app.
fn build_of(program: &Path) -> String {
    let changed = fs::metadata(program).and_then(|about| about.modified());
    let changed = changed
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    format!("{} {:?}", program.display(), changed.unwrap_or_default())
}

fn watcher_build() -> &'static NSString {
    ns_string!("WatcherBuild")
}

fn keep(build: &NSString) {
    // SAFETY: a string is one of the kinds that the defaults take.
    unsafe {
        NSUserDefaults::standardUserDefaults().setObject_forKey(Some(build), watcher_build());
    }
}

/// The watcher ended after the last quit. Does nothing when it runs.
fn run_again() -> bool {
    let started = own_id().and_then(|id| {
        Command::new("/bin/launchctl")
            .args(["kickstart", &format!("gui/{id}/{LABEL}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    });
    started.is_ok_and(|status| status.success())
}

/// The number macOS has for this person.
fn own_id() -> io::Result<u32> {
    use std::os::unix::fs::MetadataExt;
    let home = env::home_dir().ok_or(io::ErrorKind::NotFound)?;
    Ok(fs::metadata(home)?.uid())
}
