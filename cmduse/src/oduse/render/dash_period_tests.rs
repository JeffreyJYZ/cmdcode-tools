// The period invariant: the header's period and the headline's reset are one
// cut, and a second period is stated in provenance, never swapped into either.
// Helpers come from `dash_tests.rs`.
use super::tests::{frame, metered};

/// `YYYY-MM-DD` for an instant, the same calendar helper the frame header uses.
fn date(ms: i64) -> String {
    crate::oduse::render::date_of(ms.div_euclid(86_400_000))
}

#[test]
fn the_header_period_and_the_headline_reset_cannot_name_different_periods() {
    // The store month leads while the account still reports a billing period:
    // the header and the reset both name the store's cut, and the account's
    // period is stated once in the provenance block instead.
    let mut report = metered(false);
    if let Some(snapshot) = report.snapshot.as_mut() {
        snapshot.period_end = Some("2027-01-20T13:21:22.000Z".into());
    }
    let text = frame(&report);
    let header = text.lines().next().expect("the header");
    let end = report.period_end_ms.expect("the local period end");
    assert!(header.contains(" · calendar month · "), "{text}");
    assert!(
        header.ends_with(&format!(" · ends {}", date(end))),
        "the header names the reset's own period: {text}"
    );
    let secs = ((end - report.now_ms).max(0) / 1000) as u64;
    let reset = format!("resets in {}", cmduse_core::duration(secs));
    assert!(
        text.lines().nth(1).unwrap().contains(&reset),
        "the headline counts down to the header's end: {text}"
    );
    assert!(
        text.contains("account billing month ends 2027-01-20 · month figure: calendar month"),
        "the other period is stated once, in provenance: {text}"
    );

    // A started server month is the headline's own cut: the header follows the
    // window's reset, and no period note is owed.
    let text = frame(&metered(true));
    let header = text.lines().next().expect("the header");
    assert!(header.contains(" · billing month · "), "{text}");
    assert!(header.ends_with(" · ends 2027-01-15"), "{text}");
    assert!(!text.contains("account billing month"), "{text}");

    // No account answer: one period, and it is the store's.
    let mut report = metered(false);
    report.snapshot = None;
    let text = frame(&report);
    assert!(
        text.lines()
            .next()
            .unwrap()
            .contains(" · calendar month · "),
        "{text}"
    );
    assert!(!text.contains("account billing month"), "{text}");
}
