//! Who is calling, and how long to wait before the list is asked again (Andy spec 13.9,
//! technical design 15.5). Andy counts the devices in use and says how long; this is the
//! app's side of it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::Notify;
use tokio::time::timeout;

use crate::notes;

/// The wait when Andy does not say: what every version before 13.9 did.
pub const DEFAULT: Duration = Duration::from_secs(30);
const LEAST: u64 = 15;
const MOST: u64 = 3600;

/// The wait an `X-Poll-Seconds` header asks for, kept within 15 to 3600 seconds; 30 when it
/// is not a number.
pub fn wait_of(header: &str) -> Duration {
    if header.is_empty() || !header.bytes().all(|byte| byte.is_ascii_digit()) {
        return DEFAULT;
    }
    // Only too many digits can fail here.
    let seconds = header.parse().unwrap_or(MOST);
    Duration::from_secs(seconds.clamp(LEAST, MOST))
}

/// What every request says about this computer: `X-Client`, and `X-Active` once a window has
/// become active, until Andy has answered a request that said so.
pub struct Caller {
    id: String,
    /// How often a window has become active. The start counts as the first time.
    active: AtomicU64,
    /// The latest of those times that Andy has answered for.
    heard: AtomicU64,
}

impl Caller {
    pub fn new(id: String) -> Self {
        Caller {
            id,
            active: AtomicU64::new(1),
            heard: AtomicU64::new(0),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn activated(&self) {
        self.active.fetch_add(1, Ordering::SeqCst);
    }

    /// What a request made now has to tell Andy; `None` when it has heard everything. Give it
    /// back to `heard` once that request is answered.
    pub fn owed(&self) -> Option<u64> {
        let active = self.active.load(Ordering::SeqCst);
        (active > self.heard.load(Ordering::SeqCst)).then_some(active)
    }

    /// A window that became active while the request was on its way is still owed.
    pub fn heard(&self, told: u64) {
        self.heard.fetch_max(told, Ordering::SeqCst);
    }
}

impl Default for Caller {
    fn default() -> Self {
        Caller::new(notes::new_uid())
    }
}

/// The wait that is running, from the reply that set it.
pub struct Wait {
    running: Mutex<(Duration, Instant)>,
    changed: Notify,
}

impl Default for Wait {
    fn default() -> Self {
        Wait {
            running: Mutex::new((DEFAULT, Instant::now())),
            changed: Notify::new(),
        }
    }
}

impl Wait {
    fn lock(&self) -> MutexGuard<'_, (Duration, Instant)> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn due(&self) -> Instant {
        let (wait, from) = *self.lock();
        from + wait
    }

    /// The list was answered, or could not be asked: the wait starts again from now.
    pub fn set(&self, wait: Duration) {
        *self.lock() = (wait, Instant::now());
        self.wake();
    }

    /// Another reply asked for a wait. Only a shorter one than the running one counts, and it
    /// starts again from now.
    pub fn shorten(&self, wait: Duration) {
        {
            let mut running = self.lock();
            if wait >= running.0 {
                return;
            }
            *running = (wait, Instant::now());
        }
        self.wake();
    }

    /// Has `until` work out its time again.
    pub fn wake(&self) {
        // Kept for a waiter that is not there yet, so a change is never missed.
        self.changed.notify_one();
    }

    /// Resolves when the time `when` gives has come. It is asked again after each change, so a
    /// shorter wait cuts the one already running. For one waiter only.
    pub async fn until(&self, when: impl Fn(Instant) -> Instant) {
        loop {
            let left = when(self.due()).saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            let _ = timeout(left, self.changed.notified()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tauri::async_runtime::{block_on, spawn};

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn the_header_is_held_between_15_and_3600_seconds() {
        for (header, seconds) in [
            ("30", 30),
            ("300", 300),
            ("1", 15),
            ("0", 15),
            ("86400", 3600),
            ("99999999999999999999999", 3600),
            ("", 30),
            ("soon", 30),
            ("-5", 30),
            ("30.5", 30),
            (" 300", 30),
        ] {
            assert_eq!(wait_of(header), seconds * SECOND, "{header:?}");
        }
    }

    #[test]
    fn a_window_that_became_active_is_owed_until_andy_answers() {
        let caller = Caller::new("abc".to_owned());
        // The start counts.
        let first = caller.owed().expect("owed");
        // A request that failed gives nothing back.
        assert_eq!(caller.owed(), Some(first));
        caller.heard(first);
        assert_eq!(caller.owed(), None);

        caller.activated();
        let second = caller.owed().expect("owed again");
        // Active again while that request was on its way: its answer does not cover this.
        caller.activated();
        caller.heard(second);
        let third = caller.owed().expect("still owed");
        // A slow answer to the older request takes nothing back.
        caller.heard(third);
        caller.heard(second);
        assert_eq!(caller.owed(), None);
    }

    #[test]
    fn a_new_id_is_one_andy_takes() {
        assert!(notes::is_uid(Caller::default().id()));
    }

    #[test]
    fn only_a_shorter_wait_cuts_the_running_one() {
        let wait = Wait::default();
        wait.set(300 * SECOND);
        let due = wait.due();
        wait.shorten(300 * SECOND);
        wait.shorten(600 * SECOND);
        assert_eq!(wait.due(), due);
        wait.shorten(30 * SECOND);
        assert!(wait.due() < due - 200 * SECOND);
        // The list's reply sets it either way.
        wait.set(300 * SECOND);
        assert!(wait.due() > due);
    }

    #[test]
    fn a_wait_already_running_is_cut() {
        let wait = Arc::new(Wait::default());
        wait.set(300 * SECOND);
        let sleeper = {
            let wait = wait.clone();
            spawn(async move { wait.until(|due| due).await })
        };
        block_on(async {
            // Let it fall asleep for the 300 seconds first.
            tokio::time::sleep(Duration::from_millis(50)).await;
            wait.shorten(Duration::from_millis(50));
            timeout(5 * SECOND, sleeper)
                .await
                .expect("the shorter wait is followed")
                .unwrap();
        });
    }
}
