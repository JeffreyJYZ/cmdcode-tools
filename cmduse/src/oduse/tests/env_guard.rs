// One guard for the process-global variables oduse's tests inject.
//
// `OD_VELA_BIN`, `VELA_BIN` and `OD_WORKSPACE` are read out of the process
// environment, so a test in one file that pins a working stub races a test in
// another that expects no binary at all. A per-file `Mutex` cannot serialise
// across files — only a mutex shared by every one of them can — so this is the
// single home for that lock.
//
// The guard snapshots every variable it owns, clears them so each test starts
// from nothing, and puts the previous values back on drop. A variable that was
// unset is *removed* on restore, never stored as the string `"undefined"`.
use std::ffi::OsStr;
use std::sync::{Mutex, MutexGuard};

/// Every variable the oduse tests mutate, in one list so a new one cannot be
/// forgotten by the restore path.
const OWNED: [&str; 3] = ["OD_VELA_BIN", "OD_WORKSPACE", "VELA_BIN"];

/// Serialises every test that reads or writes an owned variable. Poisoning is
/// deliberately ignored: one panicking test must not cascade into its siblings.
static ENV: Mutex<()> = Mutex::new(());

pub struct EnvGuard {
    _lock: MutexGuard<'static, ()>,
    saved: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    /// Take the process-wide lock and start from a clean environment. The caller
    /// keeps the guard alive for the whole test; dropping it restores what was
    /// there before.
    pub fn acquire() -> Self {
        let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let saved = OWNED
            .iter()
            .map(|key| (*key, std::env::var(key).ok()))
            .collect();
        let guard = Self { _lock: lock, saved };
        guard.clear();
        guard
    }

    /// Pin an owned variable for the rest of the test.
    pub fn set(&self, key: &str, value: impl AsRef<OsStr>) {
        std::env::set_var(key, value);
    }

    /// Drop one owned variable, for a test proving the unset case.
    pub fn remove(&self, key: &str) {
        std::env::remove_var(key);
    }

    /// Erase every owned variable, so a test can prove a later step fails
    /// without its earlier override still in place.
    pub fn clear(&self) {
        for key in OWNED {
            std::env::remove_var(key);
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in &self.saved {
            match value {
                Some(previous) => std::env::set_var(key, previous),
                None => std::env::remove_var(key),
            }
        }
    }
}
