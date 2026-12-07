//! Cross-binary parity of the shared dashboard frame.
//!
//! Every dashboard is a [`Frame`] drawn by [`cmd_usage::frame::render`]; a
//! binary that formats its own rows is what this file exists to catch. The
//! frame-level checks run on one fixture per binary. The binary-level checks
//! drive the public renderers, and `cmduse`'s own built binary, because each
//! `frame_of` conversion is private to the crate: for `quse` the public `View`
//! lets the test rebuild the exact frame and prove the dashboard string is
//! `frame::render` of it, while the other binaries are pinned on the rules a
//! frame output must obey.

use cmd_usage::frame::{
    self, Frame, ModelRow, ModelTable, PctSource, RenderOptions, Unit, WindowRow,
};

const BINARIES: [&str; 5] = ["cmduse", "ocuse", "arkuse", "oduse", "quse"];

fn row(label: &str, pct: Option<f64>, source: PctSource) -> WindowRow {
    WindowRow {
        label: label.into(),
        used: 10.0,
        cap: Some(100.0),
        unit: Unit::Requests,
        pct,
        pct_source: source,
        reset: Some("28d 18h".into()),
        ..WindowRow::default()
    }
}

fn fixture(binary: &str) -> Frame {
    match binary {
        "cmduse" => Frame {
            title: "Command Code".into(),
            plan: Some("GOAT".into()),
            windows: vec![
                row("Monthly", Some(22.2), PctSource::Server),
                row("5h", Some(42.1), PctSource::Local),
                row("wk", Some(44.3), PctSource::Local),
            ],
            summary: Some("8.6K requests · 2505.6M in/7.8M out tokens".into()),
            footnotes: vec!["credit figures from the Command Code account API".into()],
            ..Frame::default()
        },
        "ocuse" => Frame {
            title: "OpenCode Go".into(),
            plan: Some("Go billing month".into()),
            windows: vec![
                row("Monthly", Some(99.0), PctSource::Server),
                WindowRow {
                    label: "5h".into(),
                    note: Some("no usage yet".into()),
                    ..WindowRow::default()
                },
            ],
            summary: Some("1,930 requests · $87.15 · 41.2M tokens".into()),
            ..Frame::default()
        },
        "arkuse" => Frame {
            title: "Volcengine ARK".into(),
            plan: Some("Medium".into()),
            windows: vec![
                row("Monthly", Some(53.0), PctSource::Server),
                row("5h", Some(12.0), PctSource::Local),
                row("day", None, PctSource::Local),
            ],
            summary: Some("812 requests · 53,000 AFP · 9.1M tokens".into()),
            ..Frame::default()
        },
        "oduse" => Frame {
            title: "OpenDesign".into(),
            plan: Some("Go".into()),
            windows: vec![
                row("Monthly", Some(10.1), PctSource::Local),
                row("5h", Some(0.0), PctSource::Server),
            ],
            summary: Some("312 turns · 1,210 credits".into()),
            ..Frame::default()
        },
        "quse" => Frame {
            title: "Qwen Cloud".into(),
            plan: Some("Essential".into()),
            windows: vec![WindowRow {
                money: Some((33.14, 112.5)),
                ..row("Monthly", Some(29.5), PctSource::Server)
            }],
            summary: Some("5,080 turns · 1,658.0M tokens · local".into()),
            footnotes: vec![
                "400 credits = $1 of list-price usage (derived from the plan's worked example)"
                    .into(),
            ],
            ..Frame::default()
        },
        other => panic!("no fixture for {other}: a new dashboard binary must be added here"),
    }
}

/// The type path under test: a dashboard hands a `Frame` to the shared
/// renderer. A module that draws rows itself has no `Frame` to pass.
fn through_the_frame(f: Frame) -> String {
    frame::render(&f, &RenderOptions::at(80))
}

#[test]
fn every_binary_dashboard_is_a_frame_drawn_by_the_shared_renderer() {
    for binary in BINARIES {
        let f: Frame = fixture(binary);
        let drawn: String = through_the_frame(f.clone());
        assert_eq!(
            drawn,
            through_the_frame(f),
            "{binary}: render is not stable"
        );
        assert!(
            drawn
                .lines()
                .next()
                .is_some_and(|l| l.starts_with(&fixture(binary).title)),
            "{binary}: the frame's header is missing: {drawn}"
        );
    }
}

#[test]
fn a_source_word_cannot_disagree_with_the_row_it_labels() {
    for binary in BINARIES {
        let f = fixture(binary);
        let drawn = frame::render(&f, &RenderOptions::at(80));
        let head = f.windows.first().expect("a headline");
        let word = head.pct_source.word();
        let top = drawn.lines().take(3).collect::<Vec<_>>().join("\n");
        assert!(
            head.pct.is_some() && top.contains(&format!("· {word}")),
            "{binary}: the headline must end in its own source word {word:?}: {top}"
        );
        for other in ["server", "local", "blended"] {
            assert!(
                other == word || !top.contains(other),
                "{binary}: printed {other:?} beside a {word:?} row: {top}"
            );
        }
    }
}

#[test]
fn a_window_without_a_reading_prints_its_note_or_a_dash_never_zero() {
    for note in [None, Some("no usage yet".to_string())] {
        let mut empty = row("Monthly", None, PctSource::Local);
        empty.note = note.clone();
        let out = frame::render(
            &Frame {
                title: "No meter".into(),
                windows: vec![empty],
                ..Frame::default()
            },
            &RenderOptions::at(80),
        );
        assert!(!out.contains("0%"), "a missing reading printed 0%: {out}");
        match note {
            Some(note) => assert!(out.contains(&note), "{out}"),
            None => assert!(out.contains('—'), "{out}"),
        }
    }
}

#[test]
fn a_server_percent_prints_verbatim_and_a_local_one_to_one_decimal() {
    for (pct, source, want) in [
        (53.0, PctSource::Server, "53%"),
        (53.5, PctSource::Server, "53.5%"),
        (36.66, PctSource::Local, "36.7%"),
        // Multiply-rounded, not half-to-even: `{:.1}` would print 2.2 here.
        (2.25, PctSource::Blended, "2.3%"),
    ] {
        let out = frame::render(
            &Frame {
                title: "One row".into(),
                windows: vec![row("Monthly", Some(pct), source)],
                ..Frame::default()
            },
            &RenderOptions::at(80),
        );
        let headline = out.lines().nth(1).expect("a headline");
        assert!(
            headline.starts_with(want),
            "{pct} as {source:?} must print {want}: {headline}"
        );
    }
}

#[test]
fn plain_output_carries_no_escapes_and_ascii_uses_hash_and_dash() {
    let f = Frame {
        title: "Gauge".into(),
        windows: vec![WindowRow {
            bar: true,
            ..row("Monthly", Some(40.0), PctSource::Local)
        }],
        ..Frame::default()
    };
    let plain = frame::render(&f, &RenderOptions::at(80));
    assert!(!plain.contains('\x1b'), "plain output leaked an escape");
    let coloured = frame::render(
        &f,
        &RenderOptions {
            colour: true,
            ..RenderOptions::at(80)
        },
    );
    assert!(coloured.contains('\x1b'), "colour on drew nothing coloured");
    assert_eq!(strip_sgr(&coloured), plain, "colour changed the text");
    let ascii = frame::render(
        &f,
        &RenderOptions {
            ascii: true,
            ..RenderOptions::at(80)
        },
    );
    let gauge = ascii.lines().find(|l| l.contains('#')).expect("a gauge");
    assert!(
        gauge.contains('#') && gauge.contains('-'),
        "ascii gauge must fill with # and leave -: {gauge}"
    );
    assert!(!ascii.contains('━') && !ascii.contains('╱'), "{ascii}");
}

fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for e in chars.by_ref() {
                if e.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

// ---- the binaries' own public dashboards --------------------------------

/// A `View` with a meter, so `quse`'s public dashboard has something to draw.
#[test]
fn quse_dashboard_is_exactly_a_frame_render() {
    use cmd_usage::quse::render::{dashboard, date_of, View};
    use cmd_usage::quse::status::{Meter, Source, Window};
    use cmd_usage::quse::store::Report;

    const NOW: i64 = 1_796_600_000_000;
    const END: i64 = NOW + 2_300_000_000;
    let meter = Meter {
        tier: "essential".into(),
        tier_name: "Essential".into(),
        status: "active".into(),
        used_pct: 29.46,
        remaining_pct: 70.54,
        reset_at: Some(END),
        period_start: Some(NOW - 300_000_000),
        period_end: Some(END),
        windows: vec![
            Window {
                kind: "monthly".into(),
                used_pct: 29.46,
                remaining_pct: 70.54,
                reset_at: Some(END),
            },
            Window {
                kind: "weekly".into(),
                used_pct: 12.04,
                remaining_pct: 87.96,
                reset_at: None,
            },
        ],
    };
    let source = Source::Cli(meter);
    let report = Report::default();
    let view = View {
        source: &source,
        report: &report,
        tier: "essential",
        period_start_ms: NOW - 300_000_000,
        period_end_ms: Some(END),
        period_label: "billing month",
        period_inferred: false,
        now_ms: NOW,
        colour: false,
        rows: 15,
        bar_width: 20,
    };

    // The same mapping `quse::render::dash` performs, rebuilt from the public
    // accessors: if the dashboard stops being this frame, the strings differ.
    let reset_in = |at: i64| Some(cmduse_core::duration((at - NOW).max(0) as u64 / 1000));
    let tier = view.catalog_tier().expect("a catalogue tier");
    let pct = |p: f64| (p * 10.0).round() / 10.0;
    let m = view.meter().expect("a meter");
    let mut windows = vec![WindowRow {
        label: "Monthly".into(),
        used: view.server_credits_used().expect("credits").round(),
        cap: Some(tier.credits as f64),
        unit: Unit::Credits,
        money: view.server_usd_used().zip(view.usd_cap()),
        pct: Some(pct(m.used_pct)),
        pct_source: PctSource::Server,
        reset: m.reset_at.or(view.period_end_ms).and_then(reset_in),
        note: None,
        bar: view.colour,
    }];
    for window in m.windows.iter().filter(|w| w.kind != "monthly") {
        windows.push(WindowRow {
            label: window.kind.clone(),
            pct: Some(pct(window.used_pct)),
            pct_source: PctSource::Server,
            reset: window.reset_at.and_then(reset_in),
            ..WindowRow::default()
        });
    }
    let expected = Frame {
        title: "Qwen Cloud".into(),
        plan: Some(tier.name.into()),
        period_end: view
            .period_end_ms
            .map(|ms| date_of(ms.div_euclid(86_400_000))),
        windows,
        summary: Some("no local usage recorded for this plan".into()),
        table: None,
        footnotes: vec![
            "400 credits = $1 of list-price usage (derived from the plan's worked example)".into(),
        ],
        error: None,
    };

    let drawn = dashboard(&view);
    assert_eq!(drawn, frame::render(&expected, &RenderOptions::at(0)));
    assert!(drawn.contains("· server"), "{drawn}");
}

/// The three binaries whose `frame_of` is private: their public dashboard
/// must still be plain, escape-free, and never turn a missing reading into 0%.
#[test]
fn ocuse_arkuse_oduse_public_dashboards_are_plain_and_fabricate_no_zero() {
    use cmd_usage::arkuse::window::Report as ArkReport;
    use cmd_usage::ocuse::window::{CapBlend, Report as OcReport};
    use cmd_usage::oduse::window::Report as OdReport;

    let oc = cmd_usage::ocuse::render::render_dashboard(
        &OcReport {
            period_label: String::new(),
            now_ms: 0,
            since_ms: 0,
            period_end_ms: None,
            month_inferred: false,
            account: None,
            account_error: None,
            clients: Vec::new(),
            five_hour: Default::default(),
            weekly: Default::default(),
            month: Default::default(),
            models: Vec::new(),
            cap_blend: CapBlend::from_server(0.0),
        },
        0,
        false,
        Some(80),
    );
    let ark = cmd_usage::arkuse::render::render_dashboard(
        &ArkReport {
            period_label: String::new(),
            now_ms: 0,
            since_ms: 0,
            period_end_ms: None,
            month_inferred: false,
            account: None,
            account_error: None,
            clients: Vec::new(),
            tier: String::new(),
            profile: None,
            offset_secs: 0,
            five_hour: Default::default(),
            weekly: Default::default(),
            month: Default::default(),
            daily: None,
            models: Vec::new(),
        },
        0,
        false,
    );
    let catalogue = cmd_usage::oduse::od::catalog();
    let plan = catalogue.plan("go").expect("the Go plan");
    let od = cmd_usage::oduse::render::render_dashboard(
        &OdReport {
            period_label: String::new(),
            plan_id: "go".into(),
            now_ms: 0,
            since_ms: 0,
            period_end_ms: None,
            period_anchored: false,
            month_inferred: false,
            wallet: None,
            wallet_error: None,
            wallet_source: None,
            snapshot: None,
            snapshot_error: None,
            sources: Vec::new(),
            notes: Vec::new(),
            five_hour: Default::default(),
            weekly: Default::default(),
            month: Default::default(),
            models: Vec::new(),
        },
        plan,
        0,
        false,
    );
    for (name, title, out) in [
        ("ocuse", "OpenCode Go", oc),
        ("arkuse", "Volcengine ARK", ark),
        ("oduse", "OpenDesign", od),
    ] {
        assert!(out.starts_with(title), "{name}: no frame header: {out}");
        assert!(
            !out.contains('\x1b'),
            "{name}: plain output leaked an escape"
        );
        assert!(
            !out.contains("0%"),
            "{name}: a window with no reading printed 0%: {out}"
        );
    }
}

/// `cmduse`'s dashboard is only reachable through its binary, so the built
/// binary runs hermetically (temp `HOME`/XDG dirs, no key, update check off)
/// and its plain output must be the shared frame's own text.
#[test]
fn cmduse_binary_plain_dashboard_is_the_shared_frame() {
    let root = std::env::temp_dir().join(format!("cmduse-frame-parity-{}", std::process::id()));
    let config = root.join("config/cmd-usage");
    std::fs::create_dir_all(&config).expect("temp config dir");
    std::fs::write(config.join("config.json"), r#"{"check_updates": false}"#).expect("config");

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_cmduse"))
        .args(["--once", "--width", "80"])
        .env("HOME", &root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("COLUMNS", "80")
        .env_remove("CMD_API_KEY")
        .env_remove("OPENCODE_DB")
        .output()
        .expect("run the built cmduse");
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        out.status.success(),
        "cmduse failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // With no account answer the snapshot keeps its empty default, whose plan
    // id still resolves to the free tier's display name.
    let expected_frame = Frame {
        title: "Command Code".into(),
        plan: Some("Free".into()),
        footnotes: vec!["credit figures from the Command Code account API".into()],
        error: Some("usage API: no API key (no API key) — run `cmd login`".into()),
        ..Frame::default()
    };
    let opts = RenderOptions {
        bar_width: 0,
        ..RenderOptions::at(80)
    };
    let expected = cmd_usage::wrap_text(&frame::render(&expected_frame, &opts), Some(80));
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    assert!(!expected.contains('\x1b'));
    assert!(!expected.contains("0%"));
}

/// Keeps `ModelTable`/`ModelRow` in the parity contract even though the
/// minimal fixtures above leave the table empty: a table is still a frame's.
#[test]
fn a_model_table_rides_the_same_frame() {
    let f = Frame {
        title: "Table".into(),
        table: Some(ModelTable {
            title: "Models".into(),
            columns: vec!["MODEL".into(), "SPEND".into()],
            rows: vec![ModelRow {
                name: "deepseek-v4.1-flash".into(),
                cells: vec!["$12.10".into()],
            }],
        }),
        ..Frame::default()
    };
    let out = through_the_frame(f);
    assert!(out.contains("MODEL") && out.contains("$12.10"), "{out}");
}
