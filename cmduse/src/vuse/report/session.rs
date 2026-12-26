// `vuse session`: tokens and derived cost per session.
use super::totals::Totals;
use super::{csv_row, money_note, more_tail, table_row, MONEY_HEADER, SOURCE};
use crate::render::{BOLD, DIM, RESET};
use crate::report_render::Fmt;

/// Tokens and derived cost per session, biggest spend first (name as the
/// tiebreak — the repo rule, never a map's insertion order).
///
/// `--json` carries **both** `sessions` and `projects` with the identical rows:
/// `cmduse` spelled the collection `projects` first, and a consumer that reads
/// either name must not have to branch on which binary produced the report.
pub fn session_text(since_ms: Option<i64>, limit: usize, colour: bool, fmt: Fmt) -> String {
    let loaded = super::turn::load(since_ms.unwrap_or(0), "token-pass");
    let mut groups: std::collections::BTreeMap<&str, Totals> = Default::default();
    for turn in &loaded.turns {
        groups.entry(turn.session.as_str()).or_default().add(turn);
    }
    let mut rows: Vec<(&str, Totals)> = groups.into_iter().collect();
    // Spend descending first, then the name, so a session with no priced model
    // still orders deterministically instead of drifting with map order.
    rows.sort_by(|a, b| b.1.usd.total_cmp(&a.1.usd).then_with(|| a.0.cmp(b.0)));

    match fmt {
        Fmt::Json => {
            let mut keyed = serde_json::Map::new();
            for (id, t) in &rows {
                keyed.insert((*id).to_string(), t.json());
            }
            serde_json::json!({
                "scope": "local",
                "source": SOURCE,
                "sessions": keyed.clone(),
                "projects": keyed,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = String::from(
                "session,requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd,list_cost_usd\n",
            );
            for (id, t) in &rows {
                out.push_str(&csv_row(id, t));
            }
            out
        }
        Fmt::Table => {
            let (b, r) = if colour { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colour { (DIM, RESET) } else { ("", "") };
            let mut out = format!("{b}Vercel Token Pass usage by session{r} {d}({SOURCE}){dr}\n\n");
            out.push_str(&format!(
                " {b}{:<28}{r} {:>6} {:>10} {:>10} {:>10}\n",
                "Session", "Turns", "In", "Out", MONEY_HEADER
            ));
            let shown = rows.len().min(limit);
            for (id, t) in rows.iter().take(shown) {
                // A session id is opaque and long; its tail is the part that
                // distinguishes two of them in a column this narrow.
                let short = id.rsplit('_').next().unwrap_or(id);
                out.push_str(&table_row(short, t, false));
            }
            out.push_str(&more_tail(rows.len(), shown, d, dr));
            out.push_str(&money_note(d, dr));
            if rows.is_empty() {
                out.push_str(&format!(
                    "{d}(no Vercel Token Pass sessions in the window){dr}\n"
                ));
            }
            let note = loaded.unpriced_note();
            if !note.is_empty() {
                out.push_str(&format!("{d}{note}{dr}\n"));
            }
            out
        }
    }
}
