// The `vela` meter: the real preflight shape, windows matched by duration, an
// unstarted block, the binary resolution order, and the fallback to the local
// estimate when no CLI answers. The binary is injected through `$OD_VELA_BIN`
// pointing at a shell stub, so no test spawns the real app or reaches a network.
use std::os::unix::fs::PermissionsExt;

use super::env_guard::EnvGuard;
use super::fixture::{plan, report, row, NOW_MS};
use crate::oduse::api_vela::{self, Unavailable};
use crate::oduse::snapshot;
use crate::oduse::vela_fetch;
use crate::oduse::vela_run;

/// The live answer captured on 2026-12-02: 5h 26,268/50,000 and 7d
/// 110,192/150,000, both `anchored_recurring` with server resets.
const REAL: &str = r#"{"schemaVersion":1,"funding":"coding_plan","balanceUsd":"-0.0074",
 "codingPlan":{"tier":"go","eligible":true,"windows":[
   {"durationSeconds":18000,"usedCredits":"26268","limitCredits":"50000",
    "remainingCredits":"23732","resetMode":"anchored_recurring",
    "resetsAt":"2026-12-02T09:21:22.000Z"},
   {"durationSeconds":604800,"usedCredits":"110192","limitCredits":"150000",
    "remainingCredits":"39808","resetMode":"anchored_recurring",
    "resetsAt":"2026-12-07T13:21:22.000Z"}]}}"#;

/// `billing summary` — the tier and the plan's own billing month.
const SUMMARY: &str = r#"{"balanceUsd":"-0.0074","creditsPerUsd":10000,
 "membershipTier":"go","billingInterval":"monthly","subscriptionStatus":"active",
 "subscriptionCancelAtPeriodEnd":true,
 "subscriptionCurrentPeriodStart":"2026-11-16T13:21:22.000Z",
 "subscriptionCurrentPeriodEnd":"2026-12-16T13:21:22.000Z"}"#;

/// A fixed workspace, so a test drives the fetch without a store on disk.
fn ws() -> crate::oduse::meter_resolve::Workspace {
    crate::oduse::meter_resolve::Workspace {
        id: "bojo3mq722vsiblclo937fxu".into(),
    }
}

/// Write an executable shell stub that ignores its arguments and prints `body`,
/// then point `$OD_VELA_BIN` at it for the rest of the guarded test.
fn with_stub(env: &EnvGuard, body: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("vela");
    std::fs::write(&path, format!("#!/bin/sh\ncat <<'JSON'\n{body}\nJSON\n")).expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    env.set("OD_VELA_BIN", &path);
    dir
}

#[test]
fn the_real_preflight_parses_into_the_servers_windows() {
    let meter = api_vela::parse(REAL, Some("bojo3mq722vsiblclo937fxu")).expect("parses");
    assert_eq!(meter.plan_tier.as_deref(), Some("go"));
    assert_eq!(meter.funding.as_deref(), Some("coding_plan"));
    assert_eq!(meter.balance_usd, Some(-0.0074));
    let five = meter.five_hour().expect("5h");
    assert_eq!(five.used_credits, 26_268.0);
    assert_eq!(five.limit_credits, 50_000.0);
    assert_eq!(five.remaining_credits, 23_732.0);
    assert_eq!(five.reset_label().as_deref(), Some("09:21Z"));
    let week = meter.weekly().expect("7d");
    assert_eq!(week.used_credits, 110_192.0);
    assert_eq!(week.limit_credits, 150_000.0);
    // 50,000 credits is $5 and 150,000 is $15 at 10,000 credits/USD.
    assert!((five.limit_credits * snapshot::CREDIT_TO_USD - 5.0).abs() < 1e-9);
    assert!((week.limit_credits * snapshot::CREDIT_TO_USD - 15.0).abs() < 1e-9);
}

#[test]
fn windows_are_matched_by_duration_not_by_order() {
    // The weekly block first, then the 5-hour: an index-based reader would swap
    // them, so this pins the duration match.
    let swapped = r#"{"codingPlan":{"tier":"go","windows":[
      {"durationSeconds":604800,"usedCredits":"1000","limitCredits":"150000",
       "remainingCredits":"149000","resetMode":"anchored_recurring","resetsAt":"2026-12-07T13:21:22.000Z"},
      {"durationSeconds":18000,"usedCredits":"500","limitCredits":"50000",
       "remainingCredits":"49500","resetMode":"anchored_recurring","resetsAt":"2026-12-02T09:21:22.000Z"}]}}"#;
    let meter = api_vela::parse(swapped, None).expect("parses");
    assert_eq!(meter.five_hour().expect("5h").limit_credits, 50_000.0);
    assert_eq!(meter.weekly().expect("7d").limit_credits, 150_000.0);
    // A billing-month span is its own kind, so it renders as Monthly.
    let monthly = r#"{"codingPlan":{"windows":[
      {"durationSeconds":2592000,"usedCredits":"100","limitCredits":"900000",
       "remainingCredits":"899900","resetMode":"anchored_recurring","resetsAt":"2027-01-01T00:00:00.000Z"}]}}"#;
    let meter = api_vela::parse(monthly, None).expect("parses");
    let month = meter.month().expect("month");
    assert_eq!(month.label(), "Monthly");
    assert_eq!(month.kind(), "month");
}

#[test]
fn an_unstarted_window_is_not_zero_usage() {
    // `activity_triggered` with null stamps: the block has not opened, so it
    // carries its full limit and no reset.
    let body = r#"{"codingPlan":{"tier":"go","windows":[
      {"durationSeconds":18000,"usedCredits":"0","limitCredits":"50000",
       "remainingCredits":"50000","resetMode":"activity_triggered",
       "windowStart":null,"resetsAt":null}]}}"#;
    let meter = api_vela::parse(body, None).expect("parses");
    let five = meter.five_hour().expect("5h");
    assert!(five.unstarted());
    assert_eq!(five.remaining_credits, 50_000.0);
    assert_eq!(five.used_credits, 0.0);
    // The snapshot copy keeps the state, so the renderer can say "not started".
    let snap = snapshot::from_vela(meter, None);
    let five = snap.five_hour().expect("5h");
    assert!(five.unstarted());
    assert_eq!(five.reset_label(), None);
}

#[test]
fn a_summary_supplies_the_tier_and_the_plans_own_month() {
    let meter = api_vela::parse(REAL, None).expect("parses");
    let summary = api_vela::parse_summary(SUMMARY).expect("parses");
    assert_eq!(summary.plan_tier.as_deref(), Some("go"));
    assert!(summary.active());
    let snap = snapshot::from_vela(meter, Some(&summary));
    assert_eq!(snap.source, snapshot::Source::Vela);
    assert_eq!(snap.plan_tier.as_deref(), Some("go"));
    assert_eq!(snap.period_end.as_deref(), Some("2026-12-16T13:21:22.000Z"));
}

#[test]
fn a_body_without_windows_is_an_empty_meter_not_a_crash() {
    let meter =
        api_vela::parse(r#"{"funding":"wallet","balanceUsd":"12.5"}"#, None).expect("parses");
    assert!(meter.windows.is_empty());
    assert_eq!(meter.funding.as_deref(), Some("wallet"));
    assert_eq!(meter.balance_usd, Some(12.5));
    // Garbage is a named failure, never a zero.
    assert!(matches!(
        api_vela::parse("not json", None),
        Err(Unavailable::Failed(_))
    ));
}

#[test]
fn the_binary_resolution_order_is_env_then_path_then_bundle() {
    let env = EnvGuard::acquire();
    // Nothing overridden: either `vela` is on PATH or the bundled path is used.
    let resolved = vela_run::bin();
    assert!(
        resolved.ends_with("vela"),
        "resolves to a vela binary, got {resolved}"
    );
    // `VELA_BIN` — the app's own name — is honoured when this crate's is not.
    env.set("VELA_BIN", "/nonexistent/vela-choice");
    assert_eq!(vela_run::bin(), "/nonexistent/vela-choice");
    // `OD_VELA_BIN` outranks it, so a test can pin either without fighting.
    env.set("OD_VELA_BIN", "/nonexistent/od-choice");
    assert_eq!(vela_run::bin(), "/nonexistent/od-choice");
}

#[test]
fn a_missing_binary_is_a_named_unavailable_not_an_error() {
    let env = EnvGuard::acquire();
    env.set("OD_VELA_BIN", "/nonexistent/vela-for-this-test");
    let why = vela_fetch::fetch(&ws(), None).expect_err("no binary");
    assert!(matches!(why, Unavailable::CliMissing(_)), "{why:?}");
    assert!(
        why.reason().contains("vela CLI not found"),
        "{}",
        why.reason()
    );
}

#[test]
fn the_stub_binary_supplies_the_windows_end_to_end() {
    let env = EnvGuard::acquire();
    let _dir = with_stub(&env, REAL);
    let meter = vela_fetch::fetch(&ws(), None).expect("stub answers");
    assert_eq!(meter.five_hour().expect("5h").used_credits, 26_268.0);
    assert_eq!(meter.weekly().expect("7d").used_credits, 110_192.0);
}

#[test]
fn a_server_meter_beats_the_local_estimate_and_the_two_are_named() {
    let mut r = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 30_892, 147)]);
    let go = plan("go");
    // The compact frame is the one the default dashboard prints; `render_text`
    // resolves to verbose under `cfg!(test)`, so call the compact renderer.
    let local = crate::oduse::render::render_dashboard(&r, &go, 10, false);
    assert!(local.contains("local estimate"), "{local}");
    // The server answer, through the same path the CLI would take. `now` is set
    // inside the captured windows so the reset carries a real countdown rather
    // than the fixture's far-future date.
    r.now_ms =
        cmduse_core::dates::parse_iso_utc("2026-12-02T09:00:00.000Z").expect("instant") as i64;
    r.snapshot = Some(snapshot::from_vela(
        api_vela::parse(REAL, None).expect("parses"),
        None,
    ));
    let text = crate::oduse::render::render_dashboard(&r, &go, 10, false);
    // The 5-hour and weekly cells are the server's, each on the windows line
    // with its own label; the headline is the period total.
    assert!(text.contains("5h 52.5%"), "{text}");
    assert!(text.contains("(reset 21m)"), "{text}");
    assert!(text.contains("wk 73.5%"), "{text}");
    assert!(text.contains("$120.00 used"), "{text}");
    // The line names the route that answered, and never calls a server figure
    // an estimate.
    assert!(text.contains("windows: vela"), "{text}");
    assert!(text.contains("Flash caps"), "{text}");
    assert!(!text.contains("local estimate"), "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&r, &go)).expect("json");
    assert_eq!(json["meterSource"], "vela");
    assert_eq!(json["snapshot"]["source"], "vela");
    assert_eq!(
        json["snapshot"]["windows"][0]["resetsAt"],
        "2026-12-02T09:21:22.000Z"
    );
    // With no server answer the same keys say `local`, so a consumer can tell
    // the two apart without reading prose.
    r.snapshot = None;
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&r, &go)).expect("json");
    assert_eq!(json["meterSource"], "local");
    assert!(json["snapshot"].is_null());
}
