// The Qwen Cloud Token Plan meter: the server's own percentages, from the CLI.
//
// One route answers this plan's usage:
//
//   qwencloud subscription tokenplan status --format json
//
// It is a process call, not HTTP, for the same reason `arkuse` shells out to
// `arkcli` and `oduse` to `vela`: the CLI already holds the sign-in (a
// device-flow token in the keychain), so a second credential path here would be
// a second thing to keep working. This module owns only running that command
// and reading what it printed; the plan table and every money figure live in
// `core`.
//
// **Never call `qwencloud usage summary`** (measured 2026-12-02): on an active,
// authenticated Essential plan it answers `token_plan.subscribed: false` with 0
// credits, so wiring it would print a confident zero. `tokenplan status` is the
// meter. `billing summary` is the only trustworthy record of what was actually
// paid — the plan catalogue disagrees with it — so it is exposed as `paid()`
// and a failure there never fails the meter.
//
// The payload's only window is `monthly`: the weekly quota was removed
// 2026-09-22 and there is no 5-hour block. Do not invent one. A payload carrying
// some other `windowType` is surfaced as its own `Window` row rather than
// dropped, so a plan that grows a window is visible instead of silently ignored.
//
//   {"product":"Token Plan Team Edition","period":null,
//    "individual":{"edition":"individual","status":"active",
//      "type":"token_plan_individual_essential","name":"Essential",
//      "specCode":"essential",
//      "period":{"start":"2026-12-02T12:41:56.000Z",
//                "end":"2027-01-02T16:00:00.000Z","remainingDays":31},
//      "tiers":[{"tier":"essential","windowType":"monthly","usedPct":3.0218,
//                "remainingPct":96.9781,
//                "resetAt":"2027-01-02T16:00:00.000Z"}],
//      "monthlyCredits":{"usedPct":3.0218,"remainingPct":96.9781,
//                        "resetTime":"2027-01-02T16:00:00.000Z"}}}
//
// The individual plan is what this reader reports; `team` is `not_subscribed`
// on a personal account and is ignored.
//
// Failures are named, never a zero (see `Unavailable`). `qwencloud` writes its
// errors as a JSON envelope on stderr — `{"error":{"code":"AUTH_REQUIRED",
// "message":"Not authenticated. Run: qwencloud login","exit_code":2}}` — so the
// message is lifted from the envelope rather than read as the first `{` line,
// and the process exit code is the authoritative auth signal: 2 is
// AUTH_FAILURE, 1 is a generic error (measured 2026-12-02).
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The first call in a process is the cold one: the CLI is a ~680 KB bundled
/// script that Bun has not warmed yet. Measured well under a second when warm,
/// so a longer budget only pays for the first tick of a watch frame.
pub const TIMEOUT_MS: u64 = 8_000;

/// Steady state, once the CLI is warm. A watch tick repaints every 5 s, so a
/// sample that takes longer than this keeps the previous good figure instead.
pub const STEADY_TIMEOUT_MS: u64 = 4_000;

/// `billing summary` is a second network call to the same host. It never gates
/// the meter, so it gets the short budget on every call.
pub const PAID_TIMEOUT_MS: u64 = 4_000;

/// `~/.bun/bin` is where this machine's global bun install puts the CLI, and a
/// GUI-launched process does not necessarily share the shell's `PATH`.
pub const FALLBACK_BIN: &str = "~/.bun/bin/qwencloud";

/// One window as the server reports it. `kind` is the wire's `windowType`
/// (`monthly` today); the percentages are the server's own numbers, kept
/// verbatim so a renderer prints 3.0218 rather than re-deriving it.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub kind: String,
    pub used_pct: f64,
    pub remaining_pct: f64,
    pub reset_at: Option<i64>,
}

/// The meter reduced to the fields a dashboard reads. The flat percentage
/// fields are the plan's primary (monthly) window; `windows` carries every row
/// the payload listed, so a second window is not lost.
#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    /// `specCode`, e.g. `essential` — the id `core/qwen.json` keys tiers by.
    pub tier: String,
    /// `name`, e.g. `Essential` — what a human reads.
    pub tier_name: String,
    /// `status`, e.g. `active`.
    pub status: String,
    /// The server's own percentage, never recomputed from credits.
    pub used_pct: f64,
    pub remaining_pct: f64,
    /// Epoch ms; `None` when the payload carries no instant, which is absent
    /// rather than the epoch (a far-past reset reads as long overdue).
    pub reset_at: Option<i64>,
    /// Epoch ms of the subscription month, from `individual.period`.
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    /// Every window the payload listed; `monthly` alone on today's plans.
    pub windows: Vec<Window>,
}

/// What was actually charged, from `billing summary`. The plan catalogue's
/// numbers disagree with this, so this is the figure a human is shown when the
/// question is "what did I pay" rather than "what is it worth".
#[derive(Debug, Clone, PartialEq)]
pub struct Paid {
    pub amount: f64,
    pub currency: String,
    /// The billing cycle(s) the amount covers, e.g. `2026-12`.
    pub period: String,
}

/// A named failure. Never a zero, never a crash.
#[derive(Debug, Clone, PartialEq)]
pub enum Unavailable {
    /// `$QWENCLOUD_BIN`, `qwencloud` on `PATH` and the `~/.bun/bin` fallback all
    /// failed: no CLI on this machine.
    CliMissing(String),
    /// `--no-api`: the caller promised not to shell out at all.
    Disabled,
    /// The CLI ran and refused: exit code 2 (`AUTH_FAILURE`), or an auth error
    /// on stderr. The user fixes this by running `qwencloud auth login`.
    NotLoggedIn(String),
    /// The child did not finish inside its budget.
    Timeout(u64),
    /// Exit 0, but stdout was not the JSON this module can read.
    Malformed(String),
    /// The CLI answered with an error message that is not about auth.
    Failed(String),
}

impl Unavailable {
    /// One sentence a human can act on. Never names a token — the CLI does not
    /// print one, and neither does this.
    pub fn reason(&self) -> String {
        match self {
            Unavailable::CliMissing(path) => format!("qwencloud CLI not found ({path})"),
            Unavailable::Disabled => "API disabled (--no-api)".into(),
            Unavailable::NotLoggedIn(why) => {
                format!("not logged in to Qwen Cloud ({why}); run `qwencloud auth login`")
            }
            Unavailable::Timeout(ms) => {
                format!("qwencloud did not answer within {}s", ms / 1000)
            }
            Unavailable::Malformed(why) => format!("qwencloud: unreadable answer ({why})"),
            Unavailable::Failed(why) => format!("qwencloud: {why}"),
        }
    }
    /// Auth is the one failure the user must fix in another terminal, so the
    /// renderer can offer the login command without reading the prose.
    pub fn is_not_logged_in(&self) -> bool {
        matches!(self, Unavailable::NotLoggedIn(_))
    }
}

/// Where the CLI is. `$QWENCLOUD_BIN` is read on **every** call so a test can
/// point each case at its own stub; the `PATH` walk and the `~/.bun/bin` probe
/// are cached once per process, because this runs on every watch tick and the
/// binary cannot move under a running dashboard.
pub fn bin() -> String {
    if let Ok(path) = std::env::var("QWENCLOUD_BIN") {
        let path = path.trim();
        if !path.is_empty() {
            return path.to_string();
        }
    }
    fallback_bin().to_string()
}

/// The cached half: `qwencloud` on `PATH`, else the global bun install's bin.
///
/// The cache is keyed by the `PATH` value it resolved, not held forever: a
/// watch frame calls this every tick and the binary cannot move, but a test (or
/// a user's shell change) that rewrites `PATH` must not get yesterday's answer.
fn fallback_bin() -> String {
    static RESOLVED: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
    let path = std::env::var("PATH").unwrap_or_default();
    let cache = RESOLVED.get_or_init(|| Mutex::new(None));
    let mut slot = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((for_path, resolved)) = slot.as_ref() {
        if *for_path == path {
            return resolved.clone();
        }
    }
    let resolved = on_path(&path, "qwencloud").unwrap_or_else(home_bin);
    *slot = Some((path, resolved.clone()));
    resolved
}

/// `~/.bun/bin/qwencloud` expanded against the caller's own home. An
/// unresolvable home leaves the literal path, which then fails `CliMissing`
/// naming what was tried rather than pointing at `/qwencloud`.
fn home_bin() -> String {
    match std::env::var_os("HOME") {
        Some(home) if !home.is_empty() => std::path::Path::new(&home)
            .join(".bun/bin/qwencloud")
            .to_string_lossy()
            .into_owned(),
        _ => FALLBACK_BIN.to_string(),
    }
}

fn on_path(path: &str, name: &str) -> Option<String> {
    std::env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().into_owned())
}

/// The meter: one CLI call, or a named reason it was not read.
pub fn resolve(no_api: bool) -> Source {
    if no_api {
        return Source::Unavailable(Unavailable::Disabled);
    }
    match run(
        &["subscription", "tokenplan", "status", "--format", "json"],
        TIMEOUT_MS,
    ) {
        Ok(body) => match parse(&body) {
            Ok(meter) => Source::Cli(meter),
            Err(why) => Source::Unavailable(why),
        },
        Err(why) => Source::Unavailable(why),
    }
}

/// The meter plus where it came from, so a renderer never has to branch on an
/// `Option` and never calls a server figure an estimate.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Cli(Meter),
    Unavailable(Unavailable),
}

impl Source {
    pub fn meter(&self) -> Option<&Meter> {
        match self {
            Source::Cli(m) => Some(m),
            Source::Unavailable(_) => None,
        }
    }
    pub fn error(&self) -> Option<&Unavailable> {
        match self {
            Source::Cli(_) => None,
            Source::Unavailable(why) => Some(why),
        }
    }
}

/// What was actually paid. Optional on purpose: the meter must render even when
/// billing is unreachable, unauthorized or answers a shape this build cannot
/// read, so every failure here is `None` rather than an error the caller folds
/// into the meter's.
pub fn paid() -> Option<Paid> {
    let body = run(&["billing", "summary", "--format", "json"], PAID_TIMEOUT_MS).ok()?;
    parse_paid(&body).ok()
}

/// One `qwencloud` call with a hard timeout, returning stdout. Failures carry
/// the CLI's own message, which names the reason and never a credential.
fn run(args: &[&str], timeout_ms: u64) -> Result<String, Unavailable> {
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
                return Err(classify(status.code(), &stderr));
            }
            Ok(None) => {
                if started.elapsed() >= Duration::from_millis(timeout_ms) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Unavailable::Timeout(timeout_ms));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(Unavailable::Failed(e.to_string())),
        }
    }
}

/// An error envelope: `{"error":{"code":"AUTH_REQUIRED","message":"…",
/// "exit_code":2}}`. The message is the sentence worth showing; the code is
/// what classifies it.
#[derive(Debug, Default, PartialEq)]
struct Envelope {
    code: Option<String>,
    message: Option<String>,
}

fn envelope(stderr: &str) -> Envelope {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(stderr.trim()) else {
        return Envelope::default();
    };
    let error = value.get("error");
    Envelope {
        code: error
            .and_then(|e| e.get("code"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
        message: error
            .and_then(|e| e.get("message"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
    }
}

/// Exit 2 is the CLI's `AUTH_FAILURE` (measured 2026-12-02), and the
/// `AUTH_REQUIRED`/`TOKEN_EXPIRED` codes say the same thing without a code at
/// all, so both are honoured: a wrapper that loses the status must not turn
/// "run auth login" into a generic error.
fn classify(code: Option<i32>, stderr: &str) -> Unavailable {
    let env = envelope(stderr);
    let message = env.message.clone().unwrap_or_else(|| first_message(stderr));
    let auth_code = env.code.as_deref().is_some_and(|c| {
        let c = c.to_ascii_uppercase();
        c.contains("AUTH") || c.contains("TOKEN_EXPIRED")
    });
    let auth_text = {
        let lower = message.to_lowercase();
        lower.contains("not authenticated")
            || lower.contains("not logged in")
            || lower.contains("token expired")
            || lower.contains("auth login")
    };
    if code == Some(2) || auth_code || auth_text {
        return Unavailable::NotLoggedIn(message);
    }
    if message.trim().is_empty() {
        return Unavailable::Failed(format!("exited with {}", code.unwrap_or(-1)));
    }
    Unavailable::Failed(message)
}

/// The last non-empty stderr line — the actionable sentence when no envelope is
/// there. A brace-only first line names nothing.
fn first_message(stderr: &str) -> String {
    stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .rfind(|l| *l != "{" && *l != "}")
        .unwrap_or("")
        .to_string()
}

/// Parse `tokenplan status`. The individual block is the account; a missing
/// `individual` means the payload is not this command's answer at all, which is
/// `Malformed` rather than an empty meter — an empty meter would paint `0%`.
pub fn parse(body: &str) -> Result<Meter, Unavailable> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| Unavailable::Malformed(format!("parse: {e}")))?;
    let individual = value
        .get("individual")
        .filter(|v| !v.is_null())
        .ok_or_else(|| Unavailable::Malformed("no individual plan block".into()))?;

    // `tiers[]` lists every window. `monthlyCredits` is the same monthly figure
    // in a flatter shape; it is the fallback so a payload that drops the array
    // still answers, and a payload carrying only an unknown `windowType` still
    // yields that window rather than an empty meter.
    let mut windows: Vec<Window> = individual
        .get("tiers")
        .and_then(|v| v.as_array())
        .map(|list| list.iter().filter_map(window).collect())
        .unwrap_or_default();
    if windows.is_empty() {
        windows.extend(monthly_credits(individual));
    }
    let primary = windows
        .iter()
        .find(|w| w.kind == "monthly")
        .or_else(|| windows.first());
    let (used_pct, remaining_pct, reset_at) = match primary {
        Some(w) => (w.used_pct, w.remaining_pct, w.reset_at),
        // A plan with no window at all is a real (if odd) answer: `status` says
        // something like `pending`, and there is nothing to be a percentage of.
        // Reporting 0% would claim an empty quota, so this is an error naming it.
        None => {
            return Err(Unavailable::Malformed(format!(
                "no usage window in the answer (status: {})",
                text(individual, "status").unwrap_or_else(|| "unknown".into())
            )))
        }
    };

    let period = individual.get("period").filter(|p| !p.is_null());
    let instant = |key: &str| {
        period
            .and_then(|p| p.get(key))
            .and_then(|v| v.as_str())
            .and_then(cmduse_core::dates::parse_iso_utc)
            .map(|ms| ms as i64)
    };

    Ok(Meter {
        tier: text(individual, "specCode")
            .or_else(|| text(individual, "tier"))
            .unwrap_or_default(),
        tier_name: text(individual, "name").unwrap_or_default(),
        status: text(individual, "status").unwrap_or_default(),
        used_pct,
        remaining_pct,
        reset_at,
        period_start: instant("start"),
        period_end: instant("end"),
        windows,
    })
}

/// One `tiers[]` row. `windowType` is the window's identity (`monthly` today);
/// a row without percentages cannot be a percentage of anything, so it is
/// dropped rather than printed as `0%`.
fn window(value: &serde_json::Value) -> Option<Window> {
    let used = number(value, "usedPct")?;
    Some(Window {
        kind: text(value, "windowType")
            .or_else(|| text(value, "tier"))
            .unwrap_or_else(|| "monthly".into()),
        used_pct: used,
        // Absent `remainingPct` is derived from the used figure the server did
        // send; both halves then agree by construction instead of drifting.
        remaining_pct: number(value, "remainingPct").unwrap_or((100.0 - used).max(0.0)),
        reset_at: text(value, "resetAt")
            .and_then(|s| cmduse_core::dates::parse_iso_utc(&s))
            .map(|ms| ms as i64),
    })
}

/// `monthlyCredits` is `{usedPct, remainingPct, resetTime}` — the same monthly
/// figure without the `tiers[]` wrapper, so it is the fallback window.
fn monthly_credits(individual: &serde_json::Value) -> Option<Window> {
    let block = individual.get("monthlyCredits").filter(|v| !v.is_null())?;
    let used = number(block, "usedPct")?;
    Some(Window {
        kind: "monthly".into(),
        used_pct: used,
        remaining_pct: number(block, "remainingPct").unwrap_or((100.0 - used).max(0.0)),
        reset_at: text(block, "resetTime")
            .and_then(|s| cmduse_core::dates::parse_iso_utc(&s))
            .map(|ms| ms as i64),
    })
}

/// Parse `billing summary`:
/// `{"currency":"USD","cycles":[{"billingCycle":"202612","pretaxAmount":"5.000000",
/// "tax":"0.450000","aftertaxAmount":"5.450000"}],"totals":{…}}`.
///
/// The **after-tax** amount is the one that left the account, and `totals` could
/// describe any window, so the figure comes from the newest cycle with its own
/// `billingCycle` as the period. `pretaxAmount` is deliberately not used: it
/// understates what was paid.
pub fn parse_paid(body: &str) -> Result<Paid, Unavailable> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| Unavailable::Malformed(format!("parse: {e}")))?;
    let currency = text(&value, "currency").unwrap_or("USD".into());
    let cycles = value.get("cycles").and_then(|v| v.as_array());
    if let Some(cycle) = cycles.and_then(|c| c.last()) {
        let amount = number(cycle, "aftertaxAmount")
            .or_else(|| number(cycle, "pretaxAmount"))
            .ok_or_else(|| Unavailable::Malformed("cycle carries no amount".into()))?;
        let period = text(cycle, "billingCycle").unwrap_or_default();
        return Ok(Paid {
            amount,
            currency,
            // `202612` is the wire's compact form; print it the way a human
            // reads a month, and leave an unexpected shape untouched.
            period: compact_cycle(&period),
        });
    }
    // A total with no cycles still names what was paid; the period is then the
    // payload's own range rather than an invented month.
    let amount = value
        .get("totals")
        .and_then(|t| number(t, "aftertaxAmount"))
        .ok_or_else(|| Unavailable::Malformed("no cycles and no total".into()))?;
    let period = value
        .get("period")
        .and_then(|p| {
            let from = text(p, "from").unwrap_or_default();
            let to = text(p, "to").unwrap_or_default();
            (from == to && !from.is_empty()).then(|| compact_cycle(&from))
        })
        .unwrap_or_default();
    Ok(Paid {
        amount,
        currency,
        period,
    })
}

/// `202612` -> `2026-12`. Anything else is left alone so a future format is
/// visible rather than mangled.
fn compact_cycle(raw: &str) -> String {
    match raw.len() {
        6 if raw.chars().all(|c| c.is_ascii_digit()) => {
            format!("{}-{}", &raw[..4], &raw[4..])
        }
        _ => raw.to_string(),
    }
}

/// A JSON number or a numeric string — the wire mixes both (`usedPct` is a
/// number, the money fields are strings).
fn number(value: &serde_json::Value, key: &str) -> Option<f64> {
    let field = value.get(key)?;
    field
        .as_f64()
        .or_else(|| field.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|n| n.is_finite())
}

fn text(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

// `cmduse/src/quse/tests/` does not exist yet, so these tests live here; move
// them to `tests/status.rs` when the module's `tests/mod.rs` lands.
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Mutex, MutexGuard};

    /// The live answer captured 2026-12-02 from an active Essential plan. The
    /// percentages are the server's own numbers.
    const REAL: &str = r#"{"product":"Token Plan Team Edition","period":null,
      "individual":{"edition":"individual","commodityCode":"sfm_tokenplansolo_public_intl",
        "status":"active","type":"token_plan_individual_essential","name":"Essential",
        "specCode":"essential",
        "period":{"start":"2026-12-02T12:41:56.000Z","end":"2027-01-02T16:00:00.000Z",
                  "remainingDays":31},
        "tiers":[{"tier":"essential","windowType":"monthly","usedPct":3.021879704948889,
                  "remainingPct":96.97812029505111,"resetAt":"2027-01-02T16:00:00.000Z"}],
        "monthlyCredits":{"usedPct":3.021879704948889,
                          "resetTime":"2027-01-02T16:00:00.000Z",
                          "remainingPct":96.97812029505111}},
      "team":{"edition":"team","status":"not_subscribed","specCode":null}}"#;

    /// The bill that was actually charged: USD 5.00 plus 0.45 tax.
    const BILL: &str = r#"{"period":{"from":"2026-12","to":"2026-12"},"chargeType":"all",
      "currency":"USD","cycles":[{"billingCycle":"202612","pretaxAmount":"5.000000",
      "tax":"0.450000","aftertaxAmount":"5.450000"}],
      "totals":{"pretaxAmount":"5","tax":"0.45","aftertaxAmount":"5.45"}}"#;

    /// `$QWENCLOUD_BIN` and `$PATH` are process-global, so every test that pins
    /// them takes this one lock. Snapshot, clear, restore — an unset variable is
    /// *removed* on drop, never stored as the string `"undefined"`.
    static ENV: Mutex<()> = Mutex::new(());

    struct Env {
        _lock: MutexGuard<'static, ()>,
        saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    }

    impl Env {
        fn acquire() -> Self {
            let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
            let saved = ["QWENCLOUD_BIN", "HOME", "PATH"]
                .iter()
                .map(|k| (*k, std::env::var_os(k)))
                .collect();
            let mut guard = Self { _lock: lock, saved };
            guard.remove("QWENCLOUD_BIN");
            guard
        }
        fn set(&mut self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
            std::env::set_var(key, value);
        }
        fn remove(&mut self, key: &str) {
            std::env::remove_var(key);
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            for (key, value) in &self.saved {
                match value {
                    Some(previous) => std::env::set_var(key, previous),
                    None => std::env::remove_var(key),
                }
            }
        }
    }

    /// A `sh` stub named `qwencloud` that prints `stdout`, writes `stderr` and
    /// exits `code`. Written into a temp dir, never into `$HOME`.
    fn stub(body: &str, code: i32, err: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("qwencloud");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\ncat <<'OUT'\n{body}\nOUT\ncat >&2 <<'ERR'\n{err}\nERR\nexit {code}\n"
            ),
        )
        .expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        dir
    }

    /// A stub that ignores its body and sleeps past the caller's budget.
    fn sleeper(seconds: f64) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("qwencloud");
        std::fs::write(&path, format!("#!/bin/sh\nsleep {seconds}\n")).expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        dir
    }

    #[test]
    fn the_real_payload_parses_into_the_servers_own_numbers() {
        let meter = parse(REAL).expect("parses");
        assert_eq!(meter.tier, "essential");
        assert_eq!(meter.tier_name, "Essential");
        assert_eq!(meter.status, "active");
        // Verbatim, never rounded or recomputed: the renderer prints this.
        assert_eq!(meter.used_pct, 3.021879704948889);
        assert_eq!(meter.remaining_pct, 96.97812029505111);
        // Both halves come from the server, so they still sum to 100.
        assert!((meter.used_pct + meter.remaining_pct - 100.0).abs() < 1e-9);
        let start = cmduse_core::dates::parse_iso_utc("2026-12-02T12:41:56.000Z").unwrap() as i64;
        let end = cmduse_core::dates::parse_iso_utc("2027-01-02T16:00:00.000Z").unwrap() as i64;
        assert_eq!(meter.period_start, Some(start));
        assert_eq!(meter.period_end, Some(end));
        // The month is the subscription anniversary, given by the payload.
        assert_eq!(meter.reset_at, Some(end));
        // The only window today, and it says so.
        assert_eq!(meter.windows.len(), 1);
        assert_eq!(meter.windows[0].kind, "monthly");
    }

    #[test]
    fn an_unknown_window_type_is_surfaced_not_dropped() {
        let body = r#"{"individual":{"status":"active","specCode":"essential","name":"Essential",
          "tiers":[{"windowType":"weekly","usedPct":10.0,"remainingPct":90.0,
                    "resetAt":"2026-12-08T00:00:00.000Z"},
                   {"windowType":"monthly","usedPct":4.0,"remainingPct":96.0,
                    "resetAt":"2027-01-02T16:00:00.000Z"}]}}"#;
        let meter = parse(body).expect("parses");
        assert_eq!(meter.windows.len(), 2, "a new window is visible");
        assert_eq!(meter.windows[0].kind, "weekly");
        // The flat fields stay the plan's primary window, so a future weekly
        // quota cannot silently displace the month a human reads as "usage".
        assert_eq!(meter.used_pct, 4.0);
        assert_eq!(meter.windows[1].kind, "monthly");
    }

    #[test]
    fn monthly_credits_is_the_fallback_when_tiers_is_absent() {
        let body = r#"{"individual":{"status":"active","specCode":"essential","name":"Essential",
          "monthlyCredits":{"usedPct":12.5,"remainingPct":87.5,
                            "resetTime":"2027-01-02T16:00:00.000Z"}}}"#;
        let meter = parse(body).expect("parses");
        assert_eq!(meter.used_pct, 12.5);
        assert_eq!(meter.windows.len(), 1);
        assert_eq!(meter.windows[0].kind, "monthly");
        assert_eq!(
            meter.reset_at,
            Some(cmduse_core::dates::parse_iso_utc("2027-01-02T16:00:00.000Z").unwrap() as i64)
        );
    }

    #[test]
    fn a_missing_percentage_is_absent_not_the_epoch() {
        // No reset instant: `None`, so a renderer prints no countdown rather
        // than a countdown from 1970.
        let body = r#"{"individual":{"status":"active","specCode":"essential",
          "tiers":[{"windowType":"monthly","usedPct":1.0,"remainingPct":99.0}]}}"#;
        let meter = parse(body).expect("parses");
        assert_eq!(meter.reset_at, None);
        assert_eq!(meter.period_start, None);
        assert_eq!(meter.period_end, None);
    }

    #[test]
    fn a_payload_with_no_window_is_an_error_not_zero_percent() {
        // `0%` is a measurement meaning "empty"; a plan that published no window
        // must not claim one.
        let body = r#"{"individual":{"status":"pending","specCode":"essential","tiers":[]}}"#;
        let why = parse(body).expect_err("no window");
        assert!(matches!(why, Unavailable::Malformed(_)), "{why:?}");
        assert!(why.reason().contains("pending"), "{}", why.reason());
    }

    #[test]
    fn garbage_and_a_missing_individual_block_are_malformed() {
        for body in ["not json", "[]", r#"{"product":"Token Plan"}"#] {
            let why = parse(body).expect_err("rejected");
            assert!(matches!(why, Unavailable::Malformed(_)), "{body}: {why:?}");
        }
    }

    #[test]
    fn a_string_percentage_is_accepted_beside_a_number() {
        // The wire mixes shapes elsewhere (`aftertaxAmount` is a string), so a
        // percentage arriving as one must not blank the meter.
        let body = r#"{"individual":{"status":"active","specCode":"essential",
          "tiers":[{"windowType":"monthly","usedPct":"7.5","remainingPct":"92.5"}]}}"#;
        let meter = parse(body).expect("parses");
        assert_eq!(meter.used_pct, 7.5);
        assert_eq!(meter.remaining_pct, 92.5);
    }

    #[test]
    fn the_bill_is_the_after_tax_amount_of_the_newest_cycle() {
        let paid = parse_paid(BILL).expect("parses");
        assert_eq!(paid.amount, 5.45, "what left the account, not the pretax");
        assert_eq!(paid.currency, "USD");
        assert_eq!(paid.period, "2026-12");
        // The newest cycle wins when several are listed.
        let two = r#"{"currency":"USD","cycles":[
          {"billingCycle":"202611","pretaxAmount":"8.00","aftertaxAmount":"8.50"},
          {"billingCycle":"202612","pretaxAmount":"5.00","aftertaxAmount":"5.45"}]}"#;
        let paid = parse_paid(two).expect("parses");
        assert_eq!(paid.amount, 5.45);
        assert_eq!(paid.period, "2026-12");
        // A total with no cycles still answers; an empty object does not.
        let totals = r#"{"currency":"USD","period":{"from":"2026-12","to":"2026-12"},
          "cycles":[],"totals":{"aftertaxAmount":"5.45"}}"#;
        assert_eq!(parse_paid(totals).expect("parses").period, "2026-12");
        assert!(parse_paid("{}").is_err());
        assert!(parse_paid("not json").is_err());
    }

    #[test]
    fn the_bin_prefers_the_env_then_the_path_then_the_bun_install() {
        let mut env = Env::acquire();
        env.set("QWENCLOUD_BIN", "/nonexistent/from-env");
        assert_eq!(bin(), "/nonexistent/from-env");
        // An empty override is not an override: it falls through rather than
        // trying to exec "".
        env.set("QWENCLOUD_BIN", "   ");
        let resolved = bin();
        assert!(
            resolved.ends_with("qwencloud"),
            "falls back to a qwencloud path, got {resolved}"
        );
        // With no CLI anywhere, the `~/.bun/bin` fallback is what is reported,
        // so the reason names a path a user can check.
        env.remove("QWENCLOUD_BIN");
        env.set("PATH", "/nonexistent-empty-path");
        env.set("HOME", "/tmp/quse-fake-home");
        assert_eq!(bin(), "/tmp/quse-fake-home/.bun/bin/qwencloud");
    }

    #[test]
    fn no_api_never_shells_out() {
        let mut env = Env::acquire();
        // A stub that would answer if it were ever run.
        let _dir = stub(REAL, 0, "");
        env.set("QWENCLOUD_BIN", _dir.path().join("qwencloud"));
        let source = resolve(true);
        assert!(matches!(source.error(), Some(Unavailable::Disabled)));
        assert!(source.meter().is_none());
    }

    #[test]
    fn a_healthy_stub_supplies_the_meter_end_to_end() {
        let mut env = Env::acquire();
        let _dir = stub(REAL, 0, "");
        env.set("QWENCLOUD_BIN", _dir.path().join("qwencloud"));
        let source = resolve(false);
        let meter = source.meter().expect("stub answers");
        assert_eq!(meter.tier, "essential");
        assert_eq!(meter.used_pct, 3.021879704948889);
        assert!(source.error().is_none());
    }

    #[test]
    fn a_missing_binary_is_a_named_unavailable() {
        let mut env = Env::acquire();
        env.set("QWENCLOUD_BIN", "/nonexistent/qwencloud-for-this-test");
        let source = resolve(false);
        let why = source.error().expect("unavailable");
        assert!(matches!(why, Unavailable::CliMissing(_)), "{why:?}");
        assert!(why.reason().contains("qwencloud CLI not found"), "{why:?}");
    }

    #[test]
    fn a_slow_child_is_a_timeout_never_a_zero() {
        let mut env = Env::acquire();
        let dir = sleeper(3.0);
        env.set("QWENCLOUD_BIN", dir.path().join("qwencloud"));
        let started = std::time::Instant::now();
        let why = run(&["subscription"], 100).expect_err("times out");
        assert_eq!(why, Unavailable::Timeout(100));
        // The child is killed, not merely abandoned: the call returns promptly.
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "took {:?}",
            started.elapsed()
        );
        assert!(
            why.reason().contains("did not answer within"),
            "{}",
            why.reason()
        );
    }

    #[test]
    fn a_non_zero_exit_carries_the_cli_message() {
        let mut env = Env::acquire();
        let err = r#"{"error":{"code":"UNKNOWN_OPTION","message":"unknown option '--x'",
                       "exit_code":1}}"#;
        let dir = stub("", 1, err);
        env.set("QWENCLOUD_BIN", dir.path().join("qwencloud"));
        let why = run(&["subscription"], 5_000).expect_err("fails");
        // Not auth, so it is a plain failure — and it names the message, never
        // the envelope's opening brace.
        assert!(matches!(why, Unavailable::Failed(_)), "{why:?}");
        assert_eq!(why.reason(), "qwencloud: unknown option '--x'");
    }

    #[test]
    fn exit_two_is_not_logged_in_even_as_a_reason() {
        let mut env = Env::acquire();
        let err = r#"{"error":{"code":"AUTH_REQUIRED","message":"Not authenticated. Run: qwencloud login",
                       "exit_code":2}}"#;
        let dir = stub("", 2, err);
        env.set("QWENCLOUD_BIN", dir.path().join("qwencloud"));
        let why = run(&["subscription"], 5_000).expect_err("refuses");
        assert!(matches!(why, Unavailable::NotLoggedIn(_)), "{why:?}");
        assert!(why.is_not_logged_in());
        assert!(
            why.reason().contains("qwencloud auth login"),
            "{}",
            why.reason()
        );
    }

    #[test]
    fn an_auth_error_on_stderr_is_classified_without_the_exit_code() {
        // A wrapper that swallows the status must not turn "log in" into a
        // generic failure: the TEXT is enough.
        let why = classify(Some(1), "Error: Not authenticated. Run: qwencloud login\n");
        assert!(matches!(why, Unavailable::NotLoggedIn(_)), "{why:?}");
        let expired = classify(
            Some(1),
            r#"{"error":{"code":"TOKEN_EXPIRED","message":"Token expired. Run: qwencloud auth login"}}"#,
        );
        assert!(
            matches!(expired, Unavailable::NotLoggedIn(_)),
            "{expired:?}"
        );
        // A non-auth message with no envelope still yields its sentence.
        let plain = classify(Some(1), "\n\nsomething broke\n");
        assert_eq!(plain.reason(), "qwencloud: something broke");
        // An empty stderr names the exit code rather than an empty message.
        assert!(classify(Some(7), "").reason().contains("exited with 7"));
    }

    #[test]
    fn paid_is_none_when_billing_cannot_answer() {
        let mut env = Env::acquire();
        env.set("QWENCLOUD_BIN", "/nonexistent/qwencloud-for-this-test");
        assert_eq!(paid(), None, "a billing failure never fails the meter");
        let dir = stub(
            BILL,
            2,
            "{\"error\":{\"code\":\"AUTH_REQUIRED\",\"message\":\"no\"}}",
        );
        env.set("QWENCLOUD_BIN", dir.path().join("qwencloud"));
        assert_eq!(paid(), None, "an auth refusal is absent, not an error");
        // And the meter still parses when billing is garbage.
        assert!(parse_paid("{}").is_err());
    }

    #[test]
    fn a_healthy_billing_stub_reports_what_was_paid() {
        let mut env = Env::acquire();
        let dir = stub(BILL, 0, "");
        env.set("QWENCLOUD_BIN", dir.path().join("qwencloud"));
        let paid = paid().expect("stub answers");
        assert_eq!(paid.amount, 5.45);
        assert_eq!(paid.currency, "USD");
        assert_eq!(paid.period, "2026-12");
    }
}
