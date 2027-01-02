//! A sleep that news ends.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Counts the news, so that news from before a sleep ends it too.
#[derive(Default)]
pub(crate) struct Wake {
    count: Mutex<u64>,
    changed: Condvar,
}

impl Wake {
    /// Ends every sleep that runs now, and the next one of each thread that
    /// doesn't sleep.
    pub(crate) fn news(&self) {
        *self.count.lock().unwrap() += 1;
        self.changed.notify_all();
    }

    pub(crate) fn count(&self) -> u64 {
        *self.count.lock().unwrap()
    }

    /// Sleeps until there is news that `seen` doesn't count yet, or for
    /// `limit`. Then `seen` counts it.
    pub(crate) fn sleep(&self, seen: &mut u64, limit: Option<Duration>) {
        let count = self.count.lock().unwrap();
        let count = match limit {
            Some(limit) => {
                let slept = self
                    .changed
                    .wait_timeout_while(count, limit, |count| count == seen);
                slept.unwrap().0
            }
            None => self
                .changed
                .wait_while(count, |count| count == seen)
                .unwrap(),
        };
        *seen = *count;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};
    use std::thread;

    use super::*;

    #[test]
    fn news_ends_every_sleep_whenever_it_comes() {
        const TIMES: u32 = 1000;
        // Given
        let wake = Arc::new(Wake::default());
        wake.news();
        let sleepers = [(); 2].map(|()| {
            let wake = wake.clone();
            let (tell, told) = mpsc::channel();
            thread::spawn(move || {
                let mut seen = 0;
                for _ in 0..TIMES {
                    wake.sleep(&mut seen, None);
                    let _ = tell.send(());
                }
            });
            told
        });
        for time in 1..=TIMES {
            // Then
            for told in &sleepers {
                let woke = told.recv_timeout(Duration::from_secs(5));
                assert_eq!(woke, Ok(()), "sleep {time}");
            }
            // When
            wake.news();
        }
    }
}
