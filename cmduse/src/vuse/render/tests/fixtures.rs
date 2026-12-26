// Shared fixtures for the render tests. Nothing here reads a clock or a real
// store — every view is built by hand, so the same inputs always produce the
// same frame.
use crate::vuse::render::View;
use crate::vuse::status::{Meter, Source, Window};
use crate::vuse::store::{Report, Row, Tokens};

/// The live answer captured 2026-12-02: an active Essential plan at 3.02%.
pub(super) const USED_PCT: f64 = 3.021879704948889;
pub(super) const RESET_MS: i64 = 1_798_761_600_000;
pub(super) const START_MS: i64 = 1_796_220_116_000;

pub(super) fn meter() -> Meter {
    Meter {
        tier: "essential".into(),
        tier_name: "Essential".into(),
        status: "active".into(),
        used_pct: USED_PCT,
        remaining_pct: 96.97812029505111,
        reset_at: Some(RESET_MS),
        period_start: Some(START_MS),
        period_end: Some(RESET_MS),
        windows: vec![Window {
            kind: "monthly".into(),
            used_pct: USED_PCT,
            remaining_pct: 96.97812029505111,
            reset_at: Some(RESET_MS),
        }],
    }
}

/// One turn, in the store's real shape: a cache write the provider never
/// reported is `None`, never `Some(0)`.
pub(super) fn turn(input: u64, output: u64, reasoning: u64, cache_read: u64) -> Tokens {
    Tokens {
        turns: 1,
        input,
        output,
        reasoning,
        cache_read,
        cache_write: None,
    }
}

/// A report with two priced models and the totals folded the way `store::build`
/// folds them.
pub(super) fn report() -> Report {
    let deepseek = turn(1_000_000, 100_000, 50_000, 4_000_000);
    let kimi = turn(10_000, 2_000, 0, 0);
    let mut total = Tokens::default();
    for t in [&deepseek, &kimi] {
        total.turns += t.turns;
        total.input += t.input;
        total.output += t.output;
        total.reasoning += t.reasoning;
        total.cache_read += t.cache_read;
        total.cache_write = match (total.cache_write, t.cache_write) {
            (Some(a), Some(b)) => Some(a + b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
    }
    let row = |id: &str, tokens: Tokens| Row {
        id: id.into(),
        tokens,
        last_seen_ms: Some(START_MS),
    };
    Report {
        providers: vec!["vercel-token-pass-token-plan-tmp".into()],
        by_model: vec![
            row("deepseek-v4.1-flash-1017", deepseek),
            row("moonshotai/kimi-k3", kimi),
        ],
        by_session: Vec::new(),
        total,
        sources: vec!["opencode".into()],
    }
}

/// A healthy view: the server answered, the store has rows.
pub(super) fn view<'a>(source: &'a Source, report: &'a Report) -> View<'a> {
    View {
        source,
        report,
        tier: "essential",
        period_start_ms: START_MS,
        period_end_ms: Some(RESET_MS),
        period_label: "subscription month",
        period_inferred: false,
        now_ms: START_MS,
        colour: false,
        rows: usize::MAX,
        bar_width: crate::vuse::render::DEFAULT_BAR_WIDTH,
    }
}
