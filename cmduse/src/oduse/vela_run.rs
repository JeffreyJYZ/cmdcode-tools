// Locating and running the Vela CLI — the process half of `api_vela`.
//
// The desktop app ships its own `vela` binary and holds the account credential in
// it, so a signed-in machine needs no session cookie for the window meter. This
// module owns only finding that binary and running one command under a timeout;
// what the command prints is `api_vela`'s concern.
//
// Shelling out, not HTTP, for the same reason `arkuse` shells out to `arkcli`:
// the CLI already owns the sign-in, the profile and the upstream host, so a
// second credential path here would be a second thing to keep working.
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::api_vela::Unavailable;

/// Where the CLI is. Order: `$OD_VELA_BIN` (this crate's own escape hatch for a
/// test or a non-standard install), `$VELA_BIN` (the app's own override), `vela`
/// on `PATH`, then the copy the desktop app bundles.
///
/// The two environment variables are read on every call — a getenv is free — but
/// the **`PATH` scan and the bundled-path probe are cached once per process**:
/// this runs on every watch tick, and walking `PATH` per tick bought nothing
/// when the binary cannot move under a running dashboard.
pub fn bin() -> String {
    for key in ["OD_VELA_BIN", "VELA_BIN"] {
        if let Ok(path) = std::env::var(key) {
            let path = path.trim();
            if !path.is_empty() {
                return path.to_string();
            }
        }
    }
    fallback_bin().to_string()
}

/// The part that is worth caching: the `PATH` walk and the bundled-path check.
/// An env override above this always wins, which is what keeps a test able to
/// point each case at its own stub without clearing a cache.
fn fallback_bin() -> &'static str {
    static RESOLVED: OnceLock<String> = OnceLock::new();
    RESOLVED.get_or_init(|| on_path("vela").unwrap_or_else(|| DEFAULT_BIN.to_string()))
}

/// The bundled binary's absolute path — the real one on this machine.
pub const DEFAULT_BIN: &str =
    "/Applications/Open Design.app/Contents/Resources/open-design/bin/vela";

/// `vela` on `PATH`, resolved once so a missing binary is a named reason rather
/// than an `io::Error` the caller has to classify.
fn on_path(name: &str) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().into_owned())
}

/// One `vela` call with a hard timeout, returning stdout. The CLI writes its
/// errors to stderr, so the first non-empty line is the message a user can act on
/// ("not signed in", "unknown workspace") — never a credential, which the CLI
/// does not print.
pub fn run(args: &[&str], timeout_ms: u64) -> Result<String, Unavailable> {
    run_with_workspace(args, timeout_ms, None)
}

/// Same, with the workspace id the call is about, so a `403 workspace_forbidden`
/// becomes its own variant naming that id rather than a generic CLI failure.
pub fn run_with_workspace(
    args: &[&str],
    timeout_ms: u64,
    workspace: Option<&str>,
) -> Result<String, Unavailable> {
    let bin = bin();
    let mut child = Command::new(&bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Unavailable::CliMissing(bin.clone())
            } else {
                Unavailable::Failed(e.to_string())
            }
        })?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = child
                    .wait_with_output()
                    .map_err(|e| Unavailable::Failed(format!("read stdout: {e}")))?;
                if status.success() {
                    return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
                }
                let stderr = String::from_utf8_lossy(&out.stderr);
                let why = stderr
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .unwrap_or("exited without a message");
                return Err(classify(why, workspace));
            }
            Ok(None) => {
                if started.elapsed() >= Duration::from_millis(timeout_ms) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Unavailable::Failed(format!(
                        "timed out after {timeout_ms}ms"
                    )));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(Unavailable::Failed(e.to_string())),
        }
    }
}

/// A `403 workspace_forbidden` is not "vela is unavailable": the binary ran, the
/// account is signed in, and this one workspace is not readable. Naming it
/// separately is what lets the caller tell the user to pick another one.
fn classify(stderr: &str, workspace: Option<&str>) -> Unavailable {
    let lower = stderr.to_lowercase();
    let forbidden = lower.contains("workspace_forbidden")
        || lower.contains("403")
        || lower.contains("workspace not authorized")
        || lower.contains("workspace_not_authorized");
    if forbidden {
        return Unavailable::Forbidden(workspace.unwrap_or("(unnamed workspace)").to_string());
    }
    let no_id = lower.contains("--workspace-id") && lower.contains("required");
    if no_id {
        return Unavailable::NoWorkspace;
    }
    Unavailable::Failed(stderr.to_string())
}
