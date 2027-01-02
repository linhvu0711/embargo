//! Newer versions of Embargo, which Sparkle finds and installs.

use std::cell::{Cell, OnceCell, RefCell};

use block2::{DynBlock, RcBlock};
use embargo_core::{Failed, Update, When};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_class, extern_methods,
    msg_send,
};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{
    NSBundle, NSError, NSInteger, NSOperationQueue, NSSet, NSString, NSTimer, NSURL,
    NSUserDefaults, ns_string,
};

use crate::is_in_front;

extern_class!(
    // SAFETY: as in SPUStandardUpdaterController.h.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct SPUStandardUpdaterController;
);

impl SPUStandardUpdaterController {
    extern_methods!(
        // SAFETY: as in SPUStandardUpdaterController.h. The controller
        // doesn't keep the delegate alive.
        #[unsafe(method(initWithStartingUpdater:updaterDelegate:userDriverDelegate:))]
        unsafe fn init(
            this: objc2::rc::Allocated<Self>,
            start: bool,
            delegate: Option<&Updater>,
            driver_delegate: Option<&AnyObject>,
        ) -> Retained<Self>;

        // SAFETY: as in SPUStandardUpdaterController.h.
        #[unsafe(method(updater))]
        fn updater(&self) -> Retained<SPUUpdater>;
    );
}

extern_class!(
    // SAFETY: as in SPUUpdater.h.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct SPUUpdater;
);

impl SPUUpdater {
    extern_methods!(
        // SAFETY: as in SPUUpdater.h.
        #[unsafe(method(checkForUpdatesInBackground))]
        fn check_in_background(&self);

        // SAFETY: as in SPUUpdater.h.
        #[unsafe(method(sessionInProgress))]
        fn is_busy(&self) -> bool;

        // SAFETY: as in SPUUpdater.h.
        #[unsafe(method(automaticallyChecksForUpdates))]
        fn is_automatic(&self) -> bool;

        // SAFETY: as in SPUUpdater.h.
        #[unsafe(method(setAutomaticallyChecksForUpdates:))]
        fn set_automatic(&self, on: bool);
    );
}

extern_class!(
    // SAFETY: as in SUAppcastItem.h.
    #[unsafe(super(NSObject))]
    struct SUAppcastItem;
);

impl SUAppcastItem {
    extern_methods!(
        // SAFETY: as in SUAppcastItem.h.
        #[unsafe(method(displayVersionString))]
        fn version(&self) -> Retained<NSString>;
    );
}

/// From SUErrors.h.
const NO_UPDATE: NSInteger = 1001;
const NO_TEMPORARY_FOLDER: NSInteger = 2000;
const NO_DOWNLOAD: NSInteger = 2001;
const CANCELED: NSInteger = 4007;
/// Our own no, while a block runs. Sparkle has no error below 1.
const BLOCK_RUNS: NSInteger = -1;

struct Parts {
    on_change: Box<dyn Fn(Update)>,
    sparkle: OnceCell<Retained<SPUStandardUpdaterController>>,
    shown: RefCell<Update>,
    /// When the last running block ends.
    until: Cell<Option<When>>,
    /// A check waits for Sparkle to be free.
    asked: Cell<bool>,
    /// What this check finds may be installed.
    wanted: Cell<bool>,
    /// What this check found.
    found: RefCell<Option<String>>,
    /// Installs what was downloaded, and starts Embargo again.
    install: RefCell<Option<RcBlock<dyn Fn()>>>,
}

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct Updater;

    // The methods of SPUUpdaterDelegate. Sparkle looks for each one by name.
    impl Updater {
        #[unsafe(method_id(allowedChannelsForUpdater:))]
        fn allowed_channels(&self, _: &SPUUpdater) -> Retained<NSSet<NSString>> {
            if NSUserDefaults::standardUserDefaults().boolForKey(ns_string!("Beta")) {
                NSSet::from_slice(&[ns_string!("beta")])
            } else {
                NSSet::new()
            }
        }

        /// Each check starts here, also Sparkle's own, once a day.
        #[unsafe(method(updater:mayPerformUpdateCheck:error:))]
        fn may_check(&self, _: &SPUUpdater, _: NSInteger, _: *mut *mut NSError) -> bool {
            let parts = self.ivars();
            parts.asked.set(false);
            parts.wanted.set(true);
            parts.found.replace(None);
            self.show(Update::Checking);
            true
        }

        /// A download that waits on the disk would install when the Mac
        /// starts again in the middle of a block, so none starts.
        #[unsafe(method(updater:shouldProceedWithUpdate:updateCheck:error:))]
        fn should_proceed(
            &self,
            _: &SPUUpdater,
            item: &SUAppcastItem,
            _: NSInteger,
            error: *mut *mut NSError,
        ) -> bool {
            self.find(item);
            let may = self.ivars().until.get().is_none();
            if !may && !error.is_null() {
                let no = NSError::new(BLOCK_RUNS, ns_string!("io.github.linhvu0711.embargo"));
                // SAFETY: Sparkle gives a place for an autoreleased error.
                unsafe { *error = Retained::autorelease_ptr(no) };
            }
            may
        }

        /// Also called for a download that Sparkle kept, which skips the
        /// question above.
        #[unsafe(method(updater:didFindValidUpdate:))]
        fn did_find(&self, _: &SPUUpdater, item: &SUAppcastItem) {
            self.find(item);
        }

        #[unsafe(method(updater:willInstallUpdateOnQuit:immediateInstallationBlock:))]
        fn will_install(
            &self,
            _: &SPUUpdater,
            _: &SUAppcastItem,
            install: &DynBlock<dyn Fn()>,
        ) -> bool {
            self.ivars().install.replace(Some(install.copy()));
            self.go_on();
            true
        }

        #[unsafe(method(updater:didFinishUpdateCycleForUpdateCheck:error:))]
        fn did_finish(&self, _: &SPUUpdater, _: NSInteger, error: Option<&NSError>) {
            let parts = self.ivars();
            parts.install.replace(None);
            let found = parts.found.borrow().clone();
            let state = match (error.map(NSError::code), found) {
                (None, None) | (Some(NO_UPDATE), _) => Update::UpToDate,
                (Some(BLOCK_RUNS), Some(_)) => return self.go_on(),
                // The person closed the window that asks for a password.
                (None | Some(CANCELED), Some(version)) => Update::Ready {
                    version,
                    until: None,
                },
                (Some(_), None) => Update::Failed(Failed::Check),
                (Some(NO_TEMPORARY_FOLDER | NO_DOWNLOAD), Some(version)) => {
                    Update::Failed(Failed::Download(version))
                }
                (Some(_), Some(version)) => Update::Failed(Failed::Install(version)),
            };
            self.show(state);
        }

        #[unsafe(method(updaterWillRelaunchApplication:))]
        fn will_relaunch(&self, _: &SPUUpdater) {
            if !is_in_front() {
                NSUserDefaults::standardUserDefaults().setBool_forKey(true, open_quietly());
            }
        }
    }
);

impl Updater {
    fn new(on_change: impl Fn(Update) + 'static, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Parts {
            on_change: Box::new(on_change),
            sparkle: OnceCell::new(),
            shown: RefCell::default(),
            until: Cell::default(),
            asked: Cell::default(),
            wanted: Cell::default(),
            found: RefCell::default(),
            install: RefCell::default(),
        });
        // SAFETY: NSObject's `init` takes nothing.
        unsafe { msg_send![super(this), init] }
    }

    fn sparkle(&self) -> Retained<SPUUpdater> {
        let sparkle = self.ivars().sparkle.get();
        sparkle.expect("`start` sets it first").updater()
    }

    fn show(&self, update: Update) {
        self.ivars().shown.replace(update.clone());
        (self.ivars().on_change)(update);
    }

    fn find(&self, item: &SUAppcastItem) {
        self.ivars().found.replace(Some(item.version().to_string()));
    }

    fn check(&self) {
        let parts = self.ivars();
        if parts.install.borrow().is_some() {
            parts.wanted.set(true);
            self.go_on();
        } else if !parts.asked.replace(true) {
            self.show(Update::Checking);
            self.check_when_free();
        }
    }

    /// Sparkle turns a check down while it does something else. It tells when a
    /// check ends, but not when its own start does, so this asks each second.
    fn check_when_free(&self) {
        // A check that Sparkle started by itself will do.
        if !self.ivars().asked.get() {
            return;
        }
        let sparkle = self.sparkle();
        if !sparkle.is_busy() {
            return sparkle.check_in_background();
        }
        let again = RcBlock::new(|_| on_main(Updater::check_when_free));
        // SAFETY: the timer runs the block on this same thread.
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.0, false, &again) };
    }

    /// Goes on with the version that was found, or waits for the last block.
    fn go_on(&self) {
        let parts = self.ivars();
        let until = parts.until.get();
        if until.is_some() || !parts.wanted.get() {
            let version = parts.found.borrow().clone().unwrap_or_default();
            return self.show(Update::Ready {
                version,
                until: until.filter(|_| parts.wanted.get()),
            });
        }
        let install = parts.install.borrow().clone();
        match install {
            Some(install) => {
                self.show(Update::Checking);
                install.call(());
            }
            None => self.check(),
        }
    }

    fn set_automatic(&self, on: bool) {
        self.sparkle().set_automatic(on);
        if on {
            return self.check();
        }
        self.ivars().wanted.set(false);
        if self.waits() {
            self.go_on();
        }
    }

    fn blocks_run_until(&self, until: Option<When>) {
        self.ivars().until.set(until);
        if self.waits() {
            self.go_on();
        }
    }

    fn waits(&self) -> bool {
        let shown = self.ivars().shown.borrow();
        matches!(&*shown, Update::Ready { until: Some(_), .. })
    }
}

thread_local! {
    /// Set on the main thread alone.
    static UPDATER: OnceCell<Retained<Updater>> = const { OnceCell::new() };
}

fn on_main<T>(ask: impl FnOnce(&Updater) -> T) -> T {
    UPDATER.with(|updater| ask(updater.get().expect("this is the main thread")))
}

/// Finds and installs newer versions until Embargo quits.
#[derive(Clone, Copy)]
pub struct Updates(());

impl Updates {
    /// Nothing when the app came without Sparkle. Call it once, on the main
    /// thread, where `on_change` is called too.
    pub fn start(on_change: impl Fn(Update) + 'static) -> Option<Updates> {
        let main = MainThreadMarker::new().expect("Sparkle runs on the main thread");
        let folder = NSBundle::mainBundle().privateFrameworksPath()?;
        let path = NSString::from_str(&format!("{folder}/Sparkle.framework"));
        let sparkle = NSBundle::bundleWithPath(&path)?;
        // SAFETY: this is the Sparkle that Embargo was built and signed with.
        if let Err(error) = unsafe { sparkle.loadAndReturnError() } {
            eprintln!("Embargo can't update itself: {error}");
            return None;
        }
        let updater = Updater::new(on_change, main);
        // SAFETY: `UPDATER` keeps the delegate alive until Embargo quits.
        let sparkle = unsafe {
            SPUStandardUpdaterController::init(
                SPUStandardUpdaterController::alloc(main),
                true,
                Some(&updater),
                None,
            )
        };
        let _ = updater.ivars().sparkle.set(sparkle);
        UPDATER.with(|kept| {
            let _ = kept.set(updater);
        });
        let updates = Updates(());
        if updates.is_automatic() {
            updates.check();
        }
        Some(updates)
    }

    /// Installs what it finds. Call it on the main thread.
    pub fn check(self) {
        on_main(Updater::check);
    }

    /// Whether newer versions install by themselves. Call it on the main
    /// thread.
    pub fn is_automatic(self) -> bool {
        on_main(|updater| updater.sparkle().is_automatic())
    }

    /// Call it on the main thread.
    pub fn set_automatic(self, on: bool) {
        on_main(|updater| updater.set_automatic(on));
    }

    /// Nothing installs before that moment. Call it on any thread.
    pub fn blocks_run_until(self, until: Option<When>) {
        let tell = RcBlock::new(move || on_main(|updater| updater.blocks_run_until(until)));
        // SAFETY: the block holds only a time, which any thread may hold.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&tell) };
    }
}

/// Opens this address in the person's browser.
pub fn open_page(address: &str) {
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(address)) {
        NSWorkspace::sharedWorkspace().openURL(&address);
    }
}

fn open_quietly() -> &'static NSString {
    ns_string!("OpenQuietly")
}

/// Whether an update started Embargo while the person used another app. True
/// once for each update.
pub fn start_is_quiet() -> bool {
    let defaults = NSUserDefaults::standardUserDefaults();
    let quiet = defaults.boolForKey(open_quietly());
    if quiet {
        defaults.removeObjectForKey(open_quietly());
    }
    quiet
}
