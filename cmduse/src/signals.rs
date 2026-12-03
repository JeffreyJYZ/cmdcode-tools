// An interrupt is how you leave a live dashboard, so it is a normal stop, not a
// failure: Ctrl-C (SIGINT) and a supervisor's SIGTERM both exit 0 with no output.
//
// The live frames park the cursor on a last line drawn without a trailing
// newline and may leave SGR (colour) open, so the handler first restores the
// terminal: `\r` to column 0, reset, newline. No frame hides the cursor or uses
// the alternate screen, so that is the whole restore.
//
// The handler then resets the signal to SIG_DFL and `_exit(0)`s immediately. It
// does not set a flag for the loop to notice, because that would leave a second
// Ctrl-C with nothing to act on; and it writes with `write(2)`/`_exit` only,
// both async-signal-safe. The three libc functions it needs are declared here
// rather than pulled in as a crate: they are in every unix libc, and the
// alternative (`ctrlc`) would add a dependency for the same two syscalls.

/// Signals that mean "stop normally": Ctrl-C, and a supervisor asking the
/// process to end. Values are 2 and 15 on every unix (Linux, macOS, the BSDs).
#[cfg(unix)]
pub const CLEAN_STOP: [i32; 2] = [2, 15]; // SIGINT, SIGTERM

#[cfg(unix)]
const SIG_DFL: usize = 0;

#[cfg(unix)]
mod sys {
    use std::ffi::c_void;

    extern "C" {
        #[link_name = "signal"]
        pub fn c_signal(sig: i32, handler: usize) -> usize;
        #[link_name = "write"]
        pub fn c_write(fd: i32, buf: *const c_void, count: usize) -> isize;
        #[link_name = "_exit"]
        pub fn c_exit(code: i32) -> !;
    }
}

/// Whether `sig` is an accepted, successful stop rather than an error. Pure, so
/// the decision is testable without actually raising a signal.
#[cfg(unix)]
pub fn is_clean_stop(sig: i32) -> bool {
    CLEAN_STOP.contains(&sig)
}

/// Terminal state a live frame can leave behind, restored on the way out.
#[cfg(unix)]
const RESTORE: &[u8] = b"\r\x1b[0m\n";

#[cfg(unix)]
const STDOUT: i32 = 1;

/// Install the handler. Called once at process start; a genuine error path still
/// exits non-zero because it never raises a signal.
#[cfg(unix)]
pub fn install() {
    for sig in CLEAN_STOP {
        unsafe {
            sys::c_signal(sig, handler as *const () as usize);
        }
    }
}

#[cfg(unix)]
extern "C" fn handler(sig: i32) {
    if !is_clean_stop(sig) {
        return;
    }
    unsafe {
        // A second Ctrl-C now takes the default action and kills us outright,
        // so a slow restore can never trap the process.
        sys::c_signal(sig, SIG_DFL);
        sys::c_write(
            STDOUT,
            RESTORE.as_ptr() as *const std::ffi::c_void,
            RESTORE.len(),
        );
        sys::c_exit(0);
    }
}

#[cfg(not(unix))]
pub fn install() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn ctrl_c_and_sigterm_are_clean_stops() {
        assert!(is_clean_stop(2), "SIGINT");
        assert!(is_clean_stop(15), "SIGTERM");
    }

    #[test]
    #[cfg(unix)]
    fn other_signals_are_not_treated_as_a_successful_stop() {
        // SIGHUP(1), SIGQUIT(3), SIGKILL(9), SIGSEGV(11): none means "the user
        // finished looking at the dashboard", so none may exit 0.
        for sig in [1, 3, 9, 11] {
            assert!(!is_clean_stop(sig), "signal {sig} must not exit 0");
        }
    }

    #[test]
    #[cfg(unix)]
    fn the_restore_rewinds_resets_and_ends_the_line() {
        let s = std::str::from_utf8(RESTORE).expect("utf-8");
        assert!(s.starts_with('\r'), "rewind to column 0: {s:?}");
        assert!(s.contains("\x1b[0m"), "reset SGR: {s:?}");
        assert!(s.ends_with('\n'), "end the parked line: {s:?}");
        // Nothing in the frames hides the cursor or opens the alternate screen,
        // so the restore must never claim to show a cursor it never hid.
        assert!(!s.contains("\x1b[?25h"), "no phantom cursor restore: {s:?}");
    }
}
