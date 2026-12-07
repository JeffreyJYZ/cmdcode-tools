// The source words: each one names the figure it sits with, and the footnote
// word is the JSON's `meterSource` (plus `stale`) so the two surfaces cannot
// disagree. Helpers come from `dash_tests.rs`.
use super::tests::{family, frame, headline_word, metered, note_word, plan, source_note};

#[test]
fn every_source_word_names_the_figure_it_sits_with() {
    // The live shape: the month is this store's cut while 5h/wk are the
    // account's. The words differ because the figures do - and the footnote
    // says which windows it speaks for.
    let report = metered(false);
    let text = frame(&report);
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&report, &plan("go"))).unwrap();
    assert_eq!(headline_word(&text), "local", "{text}");
    assert_eq!(
        note_word(&text),
        json["meterSource"].as_str().unwrap(),
        "{text}"
    );
    assert_eq!(note_word(&text), "vela", "{text}");
    assert!(source_note(&text).contains("(5h/wk)"), "{text}");
    assert_ne!(family(&headline_word(&text)), family(&note_word(&text)));

    // A server month: the headline is the account's too, so no scope is owed.
    let report = metered(true);
    let text = frame(&report);
    assert_eq!(headline_word(&text), "server", "{text}");
    assert_eq!(note_word(&text), "vela", "{text}");
    assert!(!source_note(&text).contains('('), "{text}");
    assert_eq!(family(&headline_word(&text)), family(&note_word(&text)));

    // No account answer at all: one word, and it is the estimate's.
    let mut report = metered(false);
    report.snapshot = None;
    let text = frame(&report);
    assert_eq!(headline_word(&text), "local", "{text}");
    assert_eq!(note_word(&text), "local estimate", "{text}");
    assert_eq!(family(&headline_word(&text)), family(&note_word(&text)));
}

#[test]
fn a_local_reading_is_the_estimate_word_while_json_keeps_its_shipped_id() {
    // The frame says `local estimate` (the word every oduse surface uses), the
    // machine surface keeps `local` as `meterSource`: same enum, two registers,
    // and this pins the pair so neither can drift alone.
    let mut report = metered(false);
    report.snapshot = None;
    let text = frame(&report);
    assert_eq!(note_word(&text), "local estimate", "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&report, &plan("go"))).unwrap();
    assert_eq!(json["meterSource"], "local");
    assert_eq!(
        crate::oduse::snapshot::Source::Local.label(),
        "local estimate"
    );
    assert_eq!(crate::oduse::snapshot::Source::Local.as_str(), "local");
}

#[test]
fn a_held_reading_keeps_its_route_and_says_it_is_stale() {
    let mut report = metered(false);
    if let Some(snapshot) = report.snapshot.as_mut() {
        snapshot.stale = Some("vela timed out".into());
    }
    let text = frame(&report);
    assert_eq!(note_word(&text), "vela stale", "{text}");
    assert!(source_note(&text).contains("(5h/wk)"), "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&crate::oduse::render::render_json(&report, &plan("go"))).unwrap();
    assert_eq!(json["meterSource"], "vela", "the route did not change");
    assert_eq!(json["snapshot"]["stale"], "vela timed out");
}
