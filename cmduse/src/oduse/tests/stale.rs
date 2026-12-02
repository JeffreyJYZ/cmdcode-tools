// A transient meter failure must not change the number on screen.
//
// A child process that times out is a missed sample, not a different
// measurement: substituting the local estimate would swing a watch frame between
// the server's 79% weekly and this store's 32% on every blip. These tests pin
// the hold-last-good rule, the no-previous fallback, and that one resolved value
// feeds both the frame and `--json`.
use std::os::unix::fs::PermissionsExt;

use super::env_guard::EnvGuard;
use super::fixture::{plan, report, row, NOW_MS};
use crate::oduse::meter_resolve;
use crate::oduse::snapshot::{Snapshot, Source, Window};

/// A stub that answers once and then hangs, long enough to trip the injected
/// timeout. Its first line of work is reading stdin, so it starts like the real
/// binary and then stalls.
fn hanging_stub(env: &EnvGuard) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("vela");
    std::fs::write(&path, "#!/bin/sh\nsleep 30\n").expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    env.set("OD_VELA_BIN", &path);
    dir
}

/// The server reading a previous tick would have produced: 79% of the weekly
/// window left used, which is nothing like the local cut's 32%.
fn server_snapshot() -> Snapshot {
    Snapshot {
        source: Source::Vela,
        workspace: Some("bojo3mq722vsiblclo937fxu".into()),
        stale: None,
        plan_tier: Some("go".into()),
        period_start: None,
        period_end: None,
        balance_usd: None,
        windows: vec![
            Window {
                kind: "5h".into(),
                remaining_credits: 45_000.0,
                limit_credits: 50_000.0,
                window_start: None,
                resets_at: Some("2026-12-02T09:21:22.000Z".into()),
            },
            Window {
                kind: "7d".into(),
                remaining_credits: 30_000.0,
                limit_credits: 150_000.0,
                window_start: None,
                resets_at: Some("2026-12-07T13:21:22.000Z".into()),
            },
        ],
    }
}

#[test]
fn a_timeout_after_a_good_read_keeps_the_previous_figure_and_marks_it_stale() {
    let env = EnvGuard::acquire();
    let _dir = hanging_stub(&env);
    let previous = server_snapshot();
    // One second is enough to prove the timeout path without a slow suite.
    let resolved = meter_resolve::resolve_keeping(
        Some(&previous),
        Some("bojo3mq722vsiblclo937fxu"),
        None,
        "http://127.0.0.1:1",
        false,
        None,
    );
    let snapshot = resolved.snapshot.expect("the held reading survives");
    // The same number, from the same route, not the local cut.
    assert_eq!(snapshot.source, Source::Vela);
    assert_eq!(snapshot.weekly().expect("7d").remaining_credits, 30_000.0);
    // And it says it is held, with the reason, rather than looking fresh.
    let stale = snapshot.stale.expect("marked stale");
    assert!(!stale.is_empty());
    assert!(resolved.error.is_some(), "the reason is reported too");
}

#[test]
fn a_timeout_with_no_previous_read_falls_back_to_the_estimate() {
    let env = EnvGuard::acquire();
    let _dir = hanging_stub(&env);
    let resolved = meter_resolve::resolve_keeping(
        None,
        Some("bojo3mq722vsiblclo937fxu"),
        None,
        "http://127.0.0.1:1",
        false,
        None,
    );
    assert!(
        resolved.snapshot.is_none(),
        "no previous answer means no figure: {resolved:?}"
    );
    let why = resolved.error.expect("the reason is named");
    assert!(!why.is_empty());
}

#[test]
fn a_stale_reading_renders_as_the_server_with_a_stale_mark() {
    let mut r = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 100, 10)]);
    r.snapshot = Some(server_snapshot().stale("vela: timed out".into()));
    let text = crate::oduse::render::render_dashboard(&r, &plan("go"), 10, false);
    // The route is still named, plus the stale mark — and never the fallback.
    assert!(text.contains("vela stale"), "{text}");
    assert!(!text.contains("local estimate"), "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&r, &plan("go"))).expect("json");
    assert_eq!(json["meterSource"], "vela");
    assert_eq!(json["snapshot"]["stale"], "vela: timed out");
}

#[test]
fn the_watch_loop_resolves_the_meter_with_hold_last_good() {
    // A regression guard: the watch loop once never resolved the meter at all,
    // so a live dashboard always showed the local cut while `-1` showed the
    // server. The source is asserted here so the two entry points cannot drift.
    let source = include_str!("../watch.rs");
    assert!(
        source.contains("meter_resolve::resolve_keeping"),
        "watch must resolve the meter, and with hold-last-good"
    );
    assert!(
        !source.contains("meter_resolve::resolve("),
        "the holding variant is the one that must be used"
    );
}

#[test]
fn one_resolved_value_feeds_both_the_frame_and_the_json() {
    let mut r = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 100, 10)]);
    // Resolve once, then render both surfaces from that one report — the shape
    // the CLI now uses, so a timeout landing between them cannot disagree.
    r.snapshot = Some(server_snapshot());
    let frame = crate::oduse::render::render_dashboard(&r, &plan("go"), 10, false);
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&r, &plan("go"))).expect("json");
    assert!(frame.contains("vela"), "{frame}");
    assert!(!frame.contains("local estimate"), "{frame}");
    assert_eq!(json["meterSource"], "vela");
    assert_eq!(json["snapshot"]["source"], "vela");
    // A local-only report reads the opposite way on both surfaces.
    let mut local = report(&[row(NOW_MS - 60_000, "deepseek-v4.1-flash", 100, 10)]);
    local.snapshot = None;
    let frame = crate::oduse::render::render_dashboard(&local, &plan("go"), 10, false);
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&local, &plan("go")))
            .expect("json");
    assert!(frame.contains("local estimate"), "{frame}");
    assert_eq!(json["meterSource"], "local");
}
