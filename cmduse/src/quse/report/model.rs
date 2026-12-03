// `quse model [id]`: tokens and derived cost per model.
use super::totals::Totals;
use super::{csv_row, money_note, more_tail, MONEY_HEADER, SOURCE};
use crate::render::{compact, money, BOLD, DIM, RESET};
use crate::report_render::Fmt;

/// Tokens and derived cost per model, biggest spend first.
///
/// A model with no published rate prints **no dollar figure** — its cost column
/// is a dash and the id appears on the provenance line, so an unpriced call can
/// never be mistaken for a free one. `since` rides beside its epoch-ms twin on
/// `--json`, the same pair every binary in this crate emits.
pub fn model_report(
    id: Option<&str>,
    since: Option<&str>,
    since_ms: Option<i64>,
    limit: usize,
    colour: bool,
    fmt: Fmt,
) -> String {
    let loaded = super::turn::load(since_ms.unwrap_or(0));
    let mut groups: std::collections::BTreeMap<&str, Totals> = Default::default();
    for turn in &loaded.turns {
        groups.entry(turn.model.as_str()).or_default().add(turn);
    }
    let mut rows: Vec<(&str, Totals)> = groups
        .into_iter()
        .filter(|(model, _)| id.is_none_or(|want| *model == want))
        .collect();
    rows.sort_by(|a, b| b.1.usd.total_cmp(&a.1.usd).then_with(|| a.0.cmp(b.0)));
    let total_usd: f64 = rows.iter().map(|(_, t)| t.usd).sum();

    match fmt {
        Fmt::Json => {
            let mut keyed = serde_json::Map::new();
            for (model, t) in &rows {
                keyed.insert((*model).to_string(), t.json());
            }
            serde_json::json!({
                "scope": "local",
                "source": SOURCE,
                "since": since,
                "sinceMs": since_ms,
                "models": keyed,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = String::from(
                "model,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,usd_upper_bound\n",
            );
            for (model, t) in &rows {
                out.push_str(&csv_row(model, t));
            }
            out
        }
        Fmt::Table => {
            let (b, r) = if colour { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colour { (DIM, RESET) } else { ("", "") };
            let mut out = format!("{b}Qwen Cloud usage by model{r} {d}({SOURCE}){dr}\n\n");
            out.push_str(&format!(
                " {b}{:<32}{r} {:>6} {:>10} {:>10}\n",
                "Model", "Turns", "Tokens", MONEY_HEADER
            ));
            let shown = rows.len().min(limit);
            for (model, t) in rows.iter().take(shown) {
                if loaded.is_unpriced(model) {
                    // No published rate: a dash, never $0.00.
                    out.push_str(&format!(
                        " {:<32} {:>6} {:>10} {:>10}\n",
                        model,
                        compact(t.turns),
                        compact(t.total_tokens()),
                        "—",
                    ));
                } else {
                    // The share is of the upper-bound column, not of any quota —
                    // a bare `100.0%` beside money reads as "100% of plan used".
                    let share = if total_usd > 0.0 {
                        format!(" {d}{:>5.1}%{dr}", t.usd / total_usd * 100.0)
                    } else {
                        String::new()
                    };
                    out.push_str(&format!(
                        " {:<32} {:>6} {:>10} {:>10}{share}\n",
                        model,
                        compact(t.turns),
                        compact(t.total_tokens()),
                        money(t.usd),
                    ));
                }
            }
            out.push_str(&more_tail(rows.len(), shown, d, dr));
            out.push_str(&money_note(d, dr));
            // The trailing percentage is a share of that same column; say so
            // rather than leaving a bare `100.0%` to read as quota consumed.
            if total_usd > 0.0 && shown > 0 {
                out.push_str(&format!(
                    "{d}share column = % of the upper-bound total{dr}\n"
                ));
            }
            if rows.is_empty() {
                let what = id.unwrap_or("models");
                out.push_str(&format!("{d}(no usage for {what} in the window){dr}\n"));
            }
            let note = loaded.unpriced_note();
            if !note.is_empty() {
                out.push_str(&format!("{d}{note}{dr}\n"));
            }
            out
        }
    }
}
