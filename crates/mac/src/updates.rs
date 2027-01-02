//! Newer versions of Embargo, which Sparkle finds and installs.

use std::cell::{OnceCell, RefCell};

use block2::{DynBlock, RcBlock};
use embargo_core::{End, Update, UpdateEvent, UpdateStep, Updating, When};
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
    rules: RefCell<Updating>,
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
            self.tell(UpdateEvent::CheckStarted);
            true
        }

        #[unsafe(method(updater:shouldProceedWithUpdate:updateCheck:error:))]
        fn should_proceed(
            &self,
            _: &SPUUpdater,
            item: &SUAppcastItem,
            _: NSInteger,
            error: *mut *mut NSError,
        ) -> bool {
            let step = self.hear(UpdateEvent::MayDownload(item.version().to_string()));
            let may = step == Some(UpdateStep::Download);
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
            self.tell(UpdateEvent::Found(item.version().to_string()));
        }

        #[unsafe(method(updater:willInstallUpdateOnQuit:immediateInstallationBlock:))]
        fn will_install(
            &self,
            _: &SPUUpdater,
            _: &SUAppcastItem,
            install: &DynBlock<dyn Fn()>,
        ) -> bool {
            self.ivars().install.replace(Some(install.copy()));
            self.tell(UpdateEvent::Downloaded);
            true
        }

        #[unsafe(method(updater:didFinishUpdateCycleForUpdateCheck:error:))]
        fn did_finish(&self, _: &SPUUpdater, _: NSInteger, error: Option<&NSError>) {
            self.ivars().install.replace(None);
            self.tell(UpdateEvent::Ended(match error.map(NSError::code) {
                None => End::Done,
                Some(NO_UPDATE) => End::NothingNew,
                Some(BLOCK_RUNS) => End::TurnedDown,
                Some(CANCELED) => End::Canceled,
                Some(NO_TEMPORARY_FOLDER | NO_DOWNLOAD) => End::NoDownload,
                Some(_) => End::Broken,
            }));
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
            rules: RefCell::default(),
            install: RefCell::default(),
        });
        // SAFETY: NSObject's `init` takes nothing.
        unsafe { msg_send![super(this), init] }
    }

    fn sparkle(&self) -> Retained<SPUUpdater> {
        let sparkle = self.ivars().sparkle.get();
        sparkle.expect("`start` sets it first").updater()
    }

    /// Shows what the rules say, and gives the step they ask for.
    fn hear(&self, event: UpdateEvent) -> Option<UpdateStep> {
        let parts = self.ivars();
        let is_downloaded = parts.install.borrow().is_some();
        let (show, step) = parts.rules.borrow_mut().hear(event, is_downloaded);
        if let Some(update) = show {
            (parts.on_change)(update);
        }
        step
    }

    fn tell(&self, event: UpdateEvent) {
        match self.hear(event) {
            Some(UpdateStep::Check) => self.check_when_free(),
            Some(UpdateStep::Install) => {
                let install = self.ivars().install.borrow().clone();
                install.expect("only what was downloaded installs").call(());
            }
            // Sparkle downloads by itself after its question got a yes.
            Some(UpdateStep::Download) | None => {}
        }
    }

    /// Sparkle turns a check down while it does something else. It tells when a
    /// check ends, but not when its own start does, so this asks each second.
    fn check_when_free(&self) {
        // A check that Sparkle started by itself will do.
        if !self.ivars().rules.borrow().wants_check() {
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
        on_main(|updater| {
            updater.tell(UpdateEvent::Automatic(updater.sparkle().is_automatic()));
        });
        Some(updates)
    }

    /// Installs what it finds. Call it on the main thread.
    pub fn check(self) {
        on_main(|updater| updater.tell(UpdateEvent::Asked));
    }

    /// Whether newer versions install by themselves. Call it on the main
    /// thread.
    pub fn is_automatic(self) -> bool {
        on_main(|updater| updater.sparkle().is_automatic())
    }

    /// Call it on the main thread.
    pub fn set_automatic(self, on: bool) {
        on_main(|updater| {
            updater.sparkle().set_automatic(on);
            updater.tell(UpdateEvent::Automatic(on));
        });
    }

    /// Nothing installs before that moment. Call it on any thread.
    pub fn blocks_run_until(self, until: Option<When>) {
        let tell = RcBlock::new(move || {
            on_main(|updater| updater.tell(UpdateEvent::BlocksRunUntil(until)));
        });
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
