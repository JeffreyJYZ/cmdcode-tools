// `vuse daily` / `vuse hourly`: tokens and derived cost per bucket.
use super::totals::Totals;
use super::{csv_row, date_of, money_note, more_tail, table_row, DAY_MS, MONEY_HEADER, SOURCE};
use crate::render::{BOLD, DIM, RESET};
use crate::report_render::Fmt;

/// Tokens and derived cost per bucket, oldest first, cut in the display
/// timezone.
///
/// `lookback_ms` bounds the read, `size_ms` is the bucket width (which names the
/// JSON key and the CSV header: a ≥24h bucket is a `day`, else an `hour`), and
/// `tz_secs` is east-positive. The shift happens **before** bucketing, so a
/// `+05:30` offset lands rows in the half-hour zones correctly instead of
/// snapping them to a UTC hour. `tz_label` is what the header names, because an
/// envelope must not claim a timezone it did not use.
///
/// `cap` trims the `Table` form only — the newest buckets survive, since a
/// daily table trimmed from the bottom would hide the days read first — while
/// `Json`/`Csv` carry every bucket.
#[allow(clippy::too_many_arguments)]
pub fn bucket_text(
    now_ms: i64,
    lookback_ms: i64,
    size_ms: i64,
    tz_secs: i64,
    tz_label: &str,
    colour: bool,
    fmt: Fmt,
    cap: usize,
) -> String {
    let loaded = super::turn::load(now_ms - lookback_ms, "token-pass");
    let shift = tz_secs * 1000;
    let mut buckets: std::collections::BTreeMap<i64, Totals> = Default::default();
    for turn in &loaded.turns {
        buckets
            .entry((turn.at_ms + shift).div_euclid(size_ms))
            .or_default()
            .add(turn);
    }
    let start = (now_ms + shift - lookback_ms).div_euclid(size_ms);
    let daily = size_ms >= DAY_MS;
    let label = if daily { "day" } else { "hour" };
    let stamp = |bucket: i64| {
        if daily {
            date_of(bucket)
        } else {
            format!(
                "{} {:02}h",
                date_of(bucket.div_euclid(24)),
                bucket.rem_euclid(24)
            )
        }
    };
    let window: Vec<(i64, Totals)> = buckets
        .range(start..)
        .map(|(bucket, t)| (*bucket, *t))
        .collect();
    let mut total = Totals::default();
    for (_, t) in &window {
        total.merge(t);
    }

    match fmt {
        Fmt::Json => {
            let mut keyed = serde_json::Map::new();
            for (bucket, t) in &window {
                keyed.insert(stamp(*bucket), t.json());
            }
            let key = if daily { "days" } else { "hours" };
            serde_json::json!({
                "scope": "local",
                "source": SOURCE,
                "total": total.json(),
                key: keyed,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut out = format!(
                "{label},requests,tokens_in,tokens_out,reasoning,cache_read,cache_write,cost_usd,list_cost_usd\n"
            );
            for (bucket, t) in &window {
                out.push_str(&csv_row(&stamp(*bucket), t));
            }
            out.push_str(&csv_row("total", &total));
            out
        }
        Fmt::Table => {
            let (b, r) = if colour { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colour { (DIM, RESET) } else { ("", "") };
            let mut out = format!(
                "{b}Vercel Token Pass usage by {label}{r} {d}({SOURCE} · {tz_label}){dr}\n\n"
            );
            out.push_str(&format!(
                " {b}{:<14}{r} {:>6} {:>10} {:>10} {:>10}\n",
                if daily { "Day" } else { "Hour" },
                "Turns",
                "In",
                "Out",
                MONEY_HEADER
            ));
            let shown = window.len().min(cap);
            for (bucket, t) in window.iter().skip(window.len() - shown) {
                out.push_str(&table_row(&stamp(*bucket), t, false));
            }
            out.push_str(&table_row("total", &total, colour));
            out.push_str(&more_tail(window.len(), shown, d, dr));
            out.push_str(&money_note(d, dr));
            let note = loaded.unpriced_note();
            if !note.is_empty() {
                out.push_str(&format!("{d}{note}{dr}\n"));
            }
            // An empty window says so: a blank table reads as a broken one.
            if window.is_empty() {
                out.push_str(&format!(
                    "{d}(no Vercel Token Pass usage in the window){dr}\n"
                ));
            }
            out
        }
    }
}
