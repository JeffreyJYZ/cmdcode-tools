// The workspace id: where it comes from, and what a caller sees when it cannot
// be read. The store lookup is driven against a real SQLite file made here, and
// the binary against a shell stub, so no test spawns the app or hits the network.
use std::os::unix::fs::PermissionsExt;

use super::env_guard::EnvGuard;
use super::fixture::{plan, report, row, NOW_MS};
use crate::oduse::api_vela::{self, Unavailable};
use crate::oduse::meter_resolve::{self, NO_WORKSPACE_REASON};

const REAL: &str = r#"{"codingPlan":{"tier":"go","windows":[
  {"durationSeconds":18000,"usedCredits":"1000","limitCredits":"50000",
   "remainingCredits":"49000","resetMode":"anchored_recurring",
   "resetsAt":"2026-12-02T09:21:22.000Z"},
  {"durationSeconds":604800,"usedCredits":"2000","limitCredits":"150000",
   "remainingCredits":"148000","resetMode":"anchored_recurring",
   "resetsAt":"2026-12-07T13:21:22.000Z"}]}}"#;

/// A store with only `workspace_projects`, so the lookup is the thing under test
/// rather than the token rows the real schema also carries.
fn store_with(id: Option<&str>) -> tempfile::NamedTempFile {
    let file = tempfile::Builder::new()
        .suffix(".sqlite")
        .tempfile()
        .expect("tempfile");
    let connection = rusqlite::Connection::open(file.path()).expect("open");
    connection
        .execute_batch(
            "CREATE TABLE workspace_projects (
                 project_id TEXT PRIMARY KEY,
                 workspace_id TEXT NOT NULL,
                 visibility TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );",
        )
        .expect("schema");
    if let Some(id) = id {
        connection
            .execute(
                "INSERT INTO workspace_projects VALUES ('p1', ?1, 'personal', 1)",
                [id],
            )
            .expect("row");
    }
    file
}

/// The most recently updated row wins when the app has several.
fn store_with_two(old: &str, new: &str) -> tempfile::NamedTempFile {
    let file = store_with(None);
    let connection = rusqlite::Connection::open(file.path()).expect("open");
    connection
        .execute(
            "INSERT INTO workspace_projects VALUES ('p1', ?1, 'personal', 1)",
            [old],
        )
        .expect("old row");
    connection
        .execute(
            "INSERT INTO workspace_projects VALUES ('p2', ?1, 'personal', 99)",
            [new],
        )
        .expect("new row");
    file
}

/// An executable stub ignoring its arguments and printing `body` on stdout, or
/// failing with `stderr` and a non-zero status when `fails` is set.
fn stub(env: &EnvGuard, body: &str, stderr: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("vela");
    let script = match stderr {
        Some(message) => format!("#!/bin/sh\necho '{message}' >&2\nexit 1\n"),
        None => format!("#!/bin/sh\ncat <<'JSON'\n{body}\nJSON\n"),
    };
    std::fs::write(&path, script).expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    env.set("OD_VELA_BIN", &path);
    dir
}

#[test]
fn the_store_supplies_the_id_when_nothing_else_names_one() {
    let _env = EnvGuard::acquire();
    let store = store_with(Some("bojo3mq722vsiblclo937fxu"));
    let ws = meter_resolve::workspace(None, Some(store.path().to_str().unwrap()))
        .expect("the store names a workspace");
    // The id the machine actually holds, whole: no truncation, no slice.
    assert_eq!(ws.id, "bojo3mq722vsiblclo937fxu");
    assert_eq!(ws.id.len(), 24);
}

#[test]
fn the_most_recently_updated_row_wins() {
    let _env = EnvGuard::acquire();
    let store = store_with_two("oldoldoldoldoldold", "bojo3mq722vsiblclo937fxu");
    let ws = meter_resolve::workspace(None, Some(store.path().to_str().unwrap())).expect("a row");
    assert_eq!(ws.id, "bojo3mq722vsiblclo937fxu");
}

#[test]
fn an_explicit_flag_outranks_the_environment_and_the_store() {
    let env = EnvGuard::acquire();
    let store = store_with(Some("fromstorefromstore"));
    let path = Some(store.path().to_str().unwrap());
    // The flag beats the environment…
    env.set("OD_WORKSPACE", "fromenvfromenvfrome");
    let ws = meter_resolve::workspace(Some("bojo3mq722vsiblclo937fxu"), path).expect("id");
    assert_eq!(ws.id, "bojo3mq722vsiblclo937fxu");
    // …and the environment beats the store.
    let ws = meter_resolve::workspace(None, path).expect("id");
    assert_eq!(ws.id, "fromenvfromenvfrome");
    env.remove("OD_WORKSPACE");
    // With neither, the store answers.
    let ws = meter_resolve::workspace(None, path).expect("id");
    assert_eq!(ws.id, "fromstorefromstore");
}

#[test]
fn a_missing_id_falls_back_with_the_reason_named() {
    let env = EnvGuard::acquire();
    // A stub that always fails, so the last-resort `team-projects list` cannot
    // supply an id from this machine's real sign-in and mask the miss.
    let _dir = stub(&env, "", Some("not signed in"));
    let store = store_with(None);
    let resolved = meter_resolve::resolve(
        None,
        None,
        "http://127.0.0.1:1",
        false,
        Some(store.path().to_str().unwrap()),
    );
    env.clear();
    assert!(resolved.snapshot.is_none(), "{resolved:?}");
    let why = resolved.error.expect("a named reason, not silence");
    assert!(why.contains("no workspace id"), "{why}");
    assert!(
        why.contains("--workspace"),
        "the reason names the fix: {why}"
    );
    // The constant and the rendered reason are the same words, so the frame and
    // `--json` cannot describe the miss differently.
    assert_eq!(why, NO_WORKSPACE_REASON);
}

#[test]
fn a_forbidden_workspace_is_not_a_missing_binary() {
    let env = EnvGuard::acquire();
    let _dir = stub(&env, "", Some("403 workspace_forbidden"));
    let store = store_with(Some("bojo3mq722vsiblclo937fxu"));
    let resolved = meter_resolve::resolve(
        None,
        None,
        "http://127.0.0.1:1",
        false,
        Some(store.path().to_str().unwrap()),
    );
    env.clear();
    let why = resolved.error.expect("a reason");
    assert!(why.contains("workspace not accessible"), "{why}");
    assert!(
        why.contains("bojo3mq722vsiblclo937fxu"),
        "names the id: {why}"
    );
    assert!(
        !why.contains("not found"),
        "a 403 is not a missing binary: {why}"
    );
    // The variant itself is distinguishable, not just the prose.
    let direct = api_vela::Unavailable::Forbidden("bojo3".into());
    assert!(direct.is_forbidden());
    assert!(!api_vela::Unavailable::CliMissing("/x".into()).is_forbidden());
}

#[test]
fn a_missing_binary_is_not_a_forbidden_workspace() {
    let env = EnvGuard::acquire();
    env.set("OD_VELA_BIN", "/nonexistent/vela-for-this-test");
    let store = store_with(Some("bojo3mq722vsiblclo937fxu"));
    let resolved = meter_resolve::resolve(
        None,
        None,
        "http://127.0.0.1:1",
        false,
        Some(store.path().to_str().unwrap()),
    );
    env.clear();
    let why = resolved.error.expect("a reason");
    assert!(why.contains("not found"), "{why}");
    assert!(!why.contains("workspace not accessible"), "{why}");
}

#[test]
fn the_resolved_id_reaches_the_snapshot_and_the_json() {
    let env = EnvGuard::acquire();
    let _dir = stub(&env, REAL, None);
    let store = store_with(Some("bojo3mq722vsiblclo937fxu"));
    let resolved = meter_resolve::resolve(
        None,
        None,
        "http://127.0.0.1:1",
        false,
        Some(store.path().to_str().unwrap()),
    );
    env.clear();
    let snapshot = resolved.snapshot.expect("the stub answers");
    assert_eq!(
        snapshot.workspace.as_deref(),
        Some("bojo3mq722vsiblclo937fxu")
    );
    let mut r = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 100, 10)]);
    r.snapshot = Some(snapshot);
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&r, &plan("go"))).expect("json");
    assert_eq!(json["meterSource"], "vela");
    assert_eq!(json["snapshot"]["workspace"], "bojo3mq722vsiblclo937fxu");
    // The frame names the route, never the fallback word.
    let text = crate::oduse::render::render_dashboard(&r, &plan("go"), 10, false);
    assert!(text.contains("vela"), "{text}");
    assert!(!text.contains("local estimate"), "{text}");
}

#[test]
fn an_unstarted_window_is_still_parsed_from_a_real_preflight() {
    // Guard against the classifier swallowing a body that only looks like an
    // error: a null `resetsAt` is a valid unstarted block, not a failure.
    let body = r#"{"codingPlan":{"tier":"go","windows":[
      {"durationSeconds":18000,"usedCredits":"0","limitCredits":"50000",
       "remainingCredits":"50000","resetMode":"activity_triggered",
       "windowStart":null,"resetsAt":null}]}}"#;
    let meter = api_vela::parse(body, Some("bojo3mq722vsiblclo937fxu")).expect("parses");
    let five = meter.five_hour().expect("5h");
    assert!(five.unstarted());
    assert_eq!(five.remaining_credits, 50_000.0);
    assert_eq!(five.used_credits, 0.0);
    assert!(!matches!(
        api_vela::parse(body, None),
        Err(Unavailable::Forbidden(_)) | Err(Unavailable::NoWorkspace)
    ));
}
