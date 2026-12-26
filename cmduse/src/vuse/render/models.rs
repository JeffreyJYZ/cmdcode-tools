// The per-model table: this machine's tokens per model, as a `ModelTable`.
//
// Tokens only, deliberately. A per-model dollar figure would be a local pricing
// of those tokens, and the provider publishes no cache rate — on a cache-heavy
// account that price reads several times the server's own usage value, so
// printing it in the same frame as the server's meter is exactly the "two guesses
// looking like two measurements" failure. The dollar estimate survives only in
// `--json` under `costUsd`/`listCostUsd`, where a consumer sees the label instead of a
// number.
use super::verbose;
use super::view::{token_total, View};
use crate::frame::{ModelRow, ModelTable};
use crate::vuse::store::Row;

/// The model table, plus how many rows the cap hid (the caller prints that as a
/// footnote; the frame itself never trims a table).
pub(super) fn model_table(view: &View) -> (Option<ModelTable>, usize) {
    let mut rows: Vec<&Row> = view
        .report
        .by_model
        .iter()
        .filter(|row| row.tokens.turns > 0)
        .collect();
    // Biggest first, name as tiebreak — the repo's sort rule.
    rows.sort_by(|a, b| {
        token_total(&b.tokens)
            .cmp(&token_total(&a.tokens))
            .then_with(|| a.id.cmp(&b.id))
    });
    if rows.is_empty() {
        return (None, 0);
    }
    let shown = if verbose() {
        rows.len()
    } else {
        rows.len().min(view.rows)
    };
    let table = ModelTable {
        title: "Models".into(),
        columns: vec!["MODEL".into(), "TURNS".into(), "TOKENS".into()],
        rows: rows
            .iter()
            .take(shown)
            .map(|row| ModelRow {
                name: row.id.clone(),
                cells: vec![
                    row.tokens.turns.to_string(),
                    cmduse_core::compact(token_total(&row.tokens)),
                ],
            })
            .collect(),
    };
    (Some(table), rows.len() - shown)
}
