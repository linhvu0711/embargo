//! Asks another app something, or tells it to do something, with Apple
//! events: the messages AppleScript sends.
//!
//! A [`Failure`] holds a number and never the text macOS adds, which can
//! repeat a page address.

use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;

use objc2::rc::{Retained, autoreleasepool};
use objc2_core_services::AEDeterminePermissionToAutomateTarget;
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventSendOptions, NSData, NSString};

/// The four letters that name a class, a property or a command.
pub type Code = [u8; 4];

pub const WINDOW: Code = *b"cwin";

/// May Embargo send events to an app?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    /// The person hasn't been asked yet.
    NotAsked,
    Refused,
    /// The app isn't running, or isn't ready yet.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    TooSlow,
    Refused,
    Gone,
    Other(i32),
}

impl Failure {
    fn from_code(code: i32) -> Self {
        match code {
            -1712 => Self::TooSlow,
            -1743 | -1744 => Self::Refused,
            -600 | -609 => Self::Gone,
            code => Self::Other(code),
        }
    }
}

/// How long an answer about permission takes at most, when there is one.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);

/// How many questions about one process may wait for an answer. Each holds a
/// thread, maybe for good.
const WAITING_LIMIT: usize = 5;

/// What macOS says about the app with this process ID, with no question to the
/// person. It sometimes never answers about an app that just started, so a
/// thread of its own asks, and `Gone` means to ask again.
pub fn permission_now(pid: i32) -> Permission {
    /// The process ID of each question without an answer.
    static WAITING: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    let mut waiting = WAITING.lock().unwrap();
    if waiting.iter().filter(|one| **one == pid).count() >= WAITING_LIMIT {
        return Permission::Gone;
    }
    let (tell, answer) = mpsc::channel();
    let asking = thread::Builder::new()
        .name("permission".into())
        .spawn(move || {
            let now = autoreleasepool(|_| Target::process(pid).permission(false));
            let mut waiting = WAITING.lock().unwrap();
            if let Some(place) = waiting.iter().position(|one| *one == pid) {
                waiting.swap_remove(place);
            }
            // Nobody listens after the limit.
            let _ = tell.send(now);
        });
    if let Err(error) = asking {
        eprintln!("Embargo can't ask macOS about a browser: {error}");
        return Permission::Gone;
    }
    waiting.push(pid);
    drop(waiting);
    answer
        .recv_timeout(ANSWER_LIMIT)
        .unwrap_or(Permission::Gone)
}

/// A value, or the name of a thing in the other app.
#[derive(Clone)]
pub struct Descriptor(Retained<NSAppleEventDescriptor>);

impl Descriptor {
    pub fn text(text: &str) -> Self {
        Self(NSAppleEventDescriptor::descriptorWithString(
            &NSString::from_str(text),
        ))
    }

    pub fn number(number: i32) -> Self {
        Self(NSAppleEventDescriptor::descriptorWithInt32(number))
    }

    pub fn yes() -> Self {
        Self(NSAppleEventDescriptor::descriptorWithBoolean(1))
    }

    pub fn class(code: Code) -> Self {
        Self(NSAppleEventDescriptor::descriptorWithTypeCode(number(code)))
    }

    fn choice(code: Code) -> Self {
        Self(NSAppleEventDescriptor::descriptorWithEnumCode(number(code)))
    }

    pub fn record(entries: &[(Code, &Descriptor)]) -> Self {
        let record = NSAppleEventDescriptor::recordDescriptor();
        for (key, value) in entries {
            record.setDescriptor_forKeyword(&value.0, number(*key));
        }
        Self(record)
    }

    /// The other app itself.
    pub fn app() -> Self {
        Self(NSAppleEventDescriptor::nullDescriptor())
    }

    /// Every window of the other app.
    pub fn windows() -> Self {
        Self::app().every(WINDOW)
    }

    pub fn every(&self, class: Code) -> Self {
        let all = Self::raw(*b"abso", &number(*b"all ").to_ne_bytes());
        self.part(class, *b"indx", &all)
    }

    /// The one at this place, counted from 1.
    pub fn nth(&self, class: Code, place: i32) -> Self {
        self.part(class, *b"indx", &Self::number(place))
    }

    pub fn with_id(&self, class: Code, id: &Self) -> Self {
        self.part(class, *b"ID  ", id)
    }

    /// Every `class` in this one whose `property` is `text`.
    pub fn every_whose(&self, class: Code, property: Code, text: &str) -> Self {
        let each = Self::raw(*b"exmn", &[]);
        let test = Self::record(&[
            (*b"relo", &Self::choice(*b"=   ")),
            (*b"obj1", &each.property(property)),
            (*b"obj2", &Self::text(text)),
        ]);
        self.part(class, *b"test", &test.turned_into(*b"cmpd"))
    }

    pub fn property(&self, property: Code) -> Self {
        self.part(*b"prop", *b"prop", &Self::class(property))
    }

    fn part(&self, class: Code, form: Code, which: &Self) -> Self {
        Self::record(&[
            (*b"want", &Self::class(class)),
            (*b"form", &Self::choice(form)),
            (*b"seld", which),
            (*b"from", self),
        ])
        .turned_into(*b"obj ")
    }

    fn raw(kind: Code, bytes: &[u8]) -> Self {
        let data = NSData::with_bytes(bytes);
        Self(
            NSAppleEventDescriptor::descriptorWithDescriptorType_data(number(kind), Some(&data))
                .expect("macOS takes any bytes here"),
        )
    }

    fn turned_into(self, kind: Code) -> Self {
        Self(
            self.0
                .coerceToDescriptorType(number(kind))
                .expect("macOS turns a record into any kind of record"),
        )
    }

    /// Where a new thing goes: after every `class` in this one.
    pub fn end_of(&self, class: Code) -> Self {
        Self::record(&[
            (*b"kobj", &self.every(class)),
            (*b"kpos", &Self::choice(*b"end ")),
        ])
        .turned_into(*b"insl")
    }

    /// The values in a list, or the value itself.
    pub fn items(&self) -> Vec<Descriptor> {
        if self.0.descriptorType() != number(*b"list") {
            return vec![self.clone()];
        }
        (1..=self.0.numberOfItems())
            .filter_map(|n| self.0.descriptorAtIndex(n))
            .map(Self)
            .collect()
    }

    pub fn is_true(&self) -> bool {
        self.0.booleanValue() != 0
    }

    /// Each text in this value, however deep its lists go. A browser answers
    /// with one list per window.
    pub fn texts(&self) -> Vec<String> {
        if self.0.descriptorType() == number(*b"list") {
            return self.items().iter().flat_map(Self::texts).collect();
        }
        self.0
            .stringValue()
            .map(|text| text.to_string())
            .into_iter()
            .collect()
    }
}

/// One running app.
pub struct Target(Retained<NSAppleEventDescriptor>);

impl Target {
    pub fn process(pid: i32) -> Self {
        Self(NSAppleEventDescriptor::descriptorWithProcessIdentifier(pid))
    }

    /// With `ask`, macOS asks the person if it hasn't yet, and this waits for
    /// the answer.
    pub fn permission(&self, ask: bool) -> Permission {
        let any = number(*b"****");
        // SAFETY: the descriptor lives as long as `self`.
        let code = unsafe { AEDeterminePermissionToAutomateTarget(self.0.aeDesc(), any, any, ask) };
        match code {
            0 => Permission::Allowed,
            -1744 => Permission::NotAsked,
            -1743 => Permission::Refused,
            _ => Permission::Gone,
        }
    }

    pub fn get(&self, what: &Descriptor, limit: Duration) -> Result<Option<Descriptor>, Failure> {
        self.send(*b"core", *b"getd", &[(*b"----", what)], limit)
    }

    pub fn set(
        &self,
        what: &Descriptor,
        value: &Descriptor,
        limit: Duration,
    ) -> Result<(), Failure> {
        let params = [(*b"----", what), (*b"data", value)];
        self.send(*b"core", *b"setd", &params, limit).map(drop)
    }

    /// Send one event and wait for its answer, but not longer than `limit`.
    pub fn send(
        &self,
        class: Code,
        id: Code,
        params: &[(Code, &Descriptor)],
        limit: Duration,
    ) -> Result<Option<Descriptor>, Failure> {
        const NEW_RETURN_ID: i16 = -1;
        const NO_TRANSACTION: i32 = 0;
        let event = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
            number(class),
            number(id),
            Some(&self.0),
            NEW_RETURN_ID,
            NO_TRANSACTION,
        );
        for (key, value) in params {
            event.setParamDescriptor_forKeyword(&value.0, number(*key));
        }
        let options =
            NSAppleEventSendOptions::WaitForReply | NSAppleEventSendOptions::NeverInteract;
        let answer = event
            .sendEventWithOptions_timeout_error(options, limit.as_secs_f64())
            .map_err(|error| Failure::from_code(error.code() as i32))?;
        let failed = answer
            .paramDescriptorForKeyword(number(*b"errn"))
            .map_or(0, |code| code.int32Value());
        if failed != 0 {
            return Err(Failure::from_code(failed));
        }
        Ok(answer
            .paramDescriptorForKeyword(number(*b"----"))
            .map(Descriptor))
    }
}

fn number(code: Code) -> u32 {
    u32::from_be_bytes(code)
}
