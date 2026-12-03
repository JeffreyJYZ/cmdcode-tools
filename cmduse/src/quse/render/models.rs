// The per-model table: this machine's tokens per model.
//
// Tokens only, deliberately. A per-model dollar figure would be a local pricing
// of those tokens, and the provider publishes no cache rate — on a cache-heavy
// account that price reads several times the server's own usage value, so
// printing it in the same frame as the server's meter is exactly the "two guesses
// looking like two measurements" failure. The dollar estimate survives only in
// `--json` under `usdUpperBound`, where a consumer sees the label instead of a
// number.
use super::ink::Ink;
use super::verbose;
use super::view::{token_total, View};
use crate::quse::store::Row;

pub(super) fn model_block(view: &View, ink: &Ink) -> String {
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
        return String::new();
    }
    let shown = if verbose() {
        rows.len()
    } else {
        rows.len().min(view.rows)
    };
    let mut out = String::from("\n");
    out.push_str(&ink.bold_on("MODEL TOKENS".into()));
    out.push('\n');
    // One pass for the values, one for the columns, so the header and every row
    // divide on exactly the same edges.
    let cells: Vec<(String, String, String)> = rows
        .iter()
        .map(|row| {
            (
                row.id.clone(),
                row.tokens.turns.to_string(),
                cmduse_core::compact(token_total(&row.tokens)),
            )
        })
        .collect();
    let widest = |pick: fn(&(String, String, String)) -> &String, header: &str| {
        cells
            .iter()
            .map(|cell| pick(cell).chars().count().max(header.chars().count()))
            .max()
            .unwrap_or(header.chars().count())
    };
    let name_w = widest(|c| &c.0, "MODEL");
    let turn_w = widest(|c| &c.1, "TURNS");
    let token_w = widest(|c| &c.2, "TOKENS");
    out.push_str(&format!(
        "{:<name_w$} {:>turn_w$} {:>token_w$}\n",
        "MODEL", "TURNS", "TOKENS",
    ));
    for (id, turns, tokens) in cells.iter().take(shown) {
        out.push_str(&format!(
            "{:<name_w$} {:>turn_w$} {:>token_w$}\n",
            id, turns, tokens,
        ));
    }
    if cells.len() > shown {
        out.push_str(&ink.dim_on(format!("… {} more", cells.len() - shown)));
        out.push('\n');
    }
    out
}
