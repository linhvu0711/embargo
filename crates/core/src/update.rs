//! What Embargo knows about a newer version of itself.

use alloc::string::String;

use crate::When;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    /// Nobody asked yet.
    #[default]
    Unknown,
    UpToDate,
    Checking,
    /// A newer version is there.
    Ready {
        version: String,
        /// It installs when the last block ends. `None` when it doesn't
        /// install by itself.
        until: Option<When>,
    },
    Failed(Failed),
}

/// What went wrong, with the version it was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    Check,
    Download(String),
    Install(String),
}

/// What Embargo learns on the way to a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    /// The person wants a check now.
    Asked,
    /// Whether newer versions install by themselves.
    Automatic(bool),
    /// When the last running block ends.
    BlocksRunUntil(Option<When>),
    /// Each check starts with this, also one that nobody asked for.
    CheckStarted,
    /// This version is there, and its download waits for a yes.
    MayDownload(String),
    /// This version is there. Maybe it was downloaded earlier.
    Found(String),
    Downloaded,
    Ended(End),
}

/// How a check ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    NothingNew,
    /// The download didn't get its yes.
    TurnedDown,
    /// The person closed the window that asks for a password.
    Canceled,
    NoDownload,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStep {
    Check,
    Download,
    Install,
}

/// Says when Embargo may check, download and install.
#[derive(Clone, Debug, Default)]
pub struct Updating {
    shown: Update,
    /// When the last running block ends.
    until: Option<When>,
    /// A check was asked for and hasn't started.
    asked: bool,
    /// What this check finds may be installed.
    wanted: bool,
    /// What this check found.
    found: Option<String>,
}

impl Updating {
    /// What to show, when that changes, and what to do then. `is_downloaded`
    /// tells whether a newer version is there to install.
    pub fn hear(
        &mut self,
        event: UpdateEvent,
        is_downloaded: bool,
    ) -> (Option<Update>, Option<UpdateStep>) {
        let (show, step) = self.decide(event, is_downloaded);
        if let Some(update) = &show {
            self.shown = update.clone();
        }
        (show, step)
    }

    /// Whether the check that was asked for must still start.
    pub fn wants_check(&self) -> bool {
        self.asked
    }

    fn decide(
        &mut self,
        event: UpdateEvent,
        is_downloaded: bool,
    ) -> (Option<Update>, Option<UpdateStep>) {
        match event {
            UpdateEvent::Asked | UpdateEvent::Automatic(true) => {
                if !is_downloaded {
                    return self.check();
                }
                self.wanted = true;
                self.go_on(is_downloaded)
            }
            UpdateEvent::Automatic(false) => {
                self.wanted = false;
                self.go_on_if_waiting(is_downloaded)
            }
            UpdateEvent::BlocksRunUntil(until) => {
                self.until = until;
                self.go_on_if_waiting(is_downloaded)
            }
            UpdateEvent::CheckStarted => {
                self.asked = false;
                self.wanted = true;
                self.found = None;
                (Some(Update::Checking), None)
            }
            // A download that waits on the disk would install when the Mac
            // starts again in the middle of a block, so none starts.
            UpdateEvent::MayDownload(version) => {
                self.found = Some(version);
                let may = self.until.is_none();
                (None, may.then_some(UpdateStep::Download))
            }
            UpdateEvent::Found(version) => {
                self.found = Some(version);
                (None, None)
            }
            UpdateEvent::Downloaded => self.go_on(is_downloaded),
            UpdateEvent::Ended(end) => {
                let show = match (end, self.found.clone()) {
                    (End::Done, None) | (End::NothingNew, _) => Update::UpToDate,
                    (End::TurnedDown, Some(_)) => return self.go_on(is_downloaded),
                    (End::Done | End::Canceled, Some(version)) => Update::Ready {
                        version,
                        until: None,
                    },
                    (_, None) => Update::Failed(Failed::Check),
                    (End::NoDownload, Some(version)) => Update::Failed(Failed::Download(version)),
                    (End::Broken, Some(version)) => Update::Failed(Failed::Install(version)),
                };
                (Some(show), None)
            }
        }
    }

    fn check(&mut self) -> (Option<Update>, Option<UpdateStep>) {
        if self.asked {
            return (None, None);
        }
        self.asked = true;
        (Some(Update::Checking), Some(UpdateStep::Check))
    }

    /// Goes on with the version that was found, or waits for the last block.
    fn go_on(&mut self, is_downloaded: bool) -> (Option<Update>, Option<UpdateStep>) {
        if self.until.is_some() || !self.wanted {
            let ready = Update::Ready {
                version: self.found.clone().unwrap_or_default(),
                until: self.until.filter(|_| self.wanted),
            };
            return (Some(ready), None);
        }
        if is_downloaded {
            return (Some(Update::Checking), Some(UpdateStep::Install));
        }
        self.check()
    }

    fn go_on_if_waiting(&mut self, is_downloaded: bool) -> (Option<Update>, Option<UpdateStep>) {
        if matches!(self.shown, Update::Ready { until: Some(_), .. }) {
            return self.go_on(is_downloaded);
        }
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Day, TimeOfDay, Timestamp};

    #[test]
    fn installs_an_update_only_while_no_block_runs() {
        use UpdateEvent::*;
        let end = When {
            at: Timestamp(0),
            days_ahead: 0,
            day: Day::Monday,
            time: TimeOfDay::at_minute(17 * 60),
        };
        let version = || String::from("1.2");
        let ready = |until| {
            let version = version();
            Some(Update::Ready { version, until })
        };
        let checking = Some(Update::Checking);
        let block = BlocksRunUntil(Some(end));
        let free = BlocksRunUntil(None);
        let may = MayDownload(version());
        let no = Ended(End::TurnedDown);
        let off = Automatic(false);
        let install = (checking.clone(), Some(UpdateStep::Install));
        let check = (checking, Some(UpdateStep::Check));
        let waits = (ready(Some(end)), None);
        let nothing = (None, None);
        type Row<'a> = (&'a [UpdateEvent], (Option<Update>, Option<UpdateStep>));
        let table: [Row; 8] = [
            (&[Downloaded], install.clone()),
            (&[block.clone(), Downloaded], waits.clone()),
            (&[block.clone(), Downloaded, free.clone()], install),
            (&[block.clone(), may.clone()], nothing.clone()),
            (&[block.clone(), may.clone(), no.clone()], waits),
            (&[block.clone(), may, no, free.clone()], check),
            (
                &[block.clone(), Downloaded, off.clone()],
                (ready(None), None),
            ),
            (&[block, Downloaded, off, free], nothing),
        ];
        for (events, expected) in table {
            // Given
            let mut updating = Updating::default();
            updating.hear(CheckStarted, false);
            updating.hear(Found(version()), false);
            // When
            let mut last = (None, None);
            let mut is_downloaded = false;
            for event in events {
                is_downloaded |= *event == Downloaded;
                last = updating.hear(event.clone(), is_downloaded);
            }
            // Then
            assert_eq!(last, expected, "{events:?}");
        }
    }
}
