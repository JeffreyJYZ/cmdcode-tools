use crate::render::{color_for, compact, money, BOLD, CYAN, DIM, RESET};

/// JSON envelope keys for the four report commands. All four binaries live in
/// this crate and each asserts its own emitter against these in a unit test, so
/// the envelopes cannot drift apart the way they did on 2026-11-13 (`cmduse` said
/// `projects` where the others said `sessions`, and had no `source` on `daily`).
/// Sorted, so a test can compare directly against a map's key order.
/// Test-only on purpose: production code must not read the contract back and
/// assert itself, or a wrong emitter would agree with a wrong constant.
#[cfg(test)]
pub const REPORT_DAILY_KEYS: [&str; 4] = ["days", "scope", "source", "total"];
#[cfg(test)]
pub const REPORT_HOURLY_KEYS: [&str; 4] = ["hours", "scope", "source", "total"];
#[cfg(test)]
pub const REPORT_MODEL_KEYS: [&str; 5] = ["models", "scope", "since", "sinceMs", "source"];
#[cfg(test)]
pub const REPORT_SESSION_KEYS: [&str; 4] = ["projects", "scope", "sessions", "source"];

/// The keys every `statusline --json` carries, whatever the binary. Sorted, so
/// a test compares directly against a map's key order. One list, not four: a
/// fourth hand-written copy is how the envelope keys drifted in the first place.
/// A family may add its own unit keys on top (`afp`, `capLabel`, `walletUsd`,
/// `account`), but it may never drop one of these — that is what this asserts.
#[cfg(test)]
pub const STATUSLINE_KEYS: [&str; 14] = [
    "fiveHourCap",
    "fiveHourSpent",
    "fiveHourUsed",
    "model",
    "monthCap",
    "monthSpent",
    "monthlyRemaining",
    "period",
    "periodEnd",
    "plan",
    "source",
    "weeklyCap",
    "weeklySpent",
    "weeklyUsed",
];

/// Family unit keys allowed on top of the shared set. One list, not four: a
/// binary that invents a new extra must add it here deliberately, and a dropped
/// shared key still fails the assertion below.
#[cfg(test)]
pub const STATUSLINE_EXTRA_KEYS: [&str; 15] = [
    "account",
    "accountError",
    "afp",
    "capLabel",
    "catalogAgeSecs",
    "catalogAt",
    "catalogSource",
    "creditsPerUsd",
    "localTurns",
    "meterSource",
    "month_pct",
    "month_pct_source",
    "snapshotError",
    "walletSource",
    "walletUsd",
];

/// The shared assertion every binary's statusline test calls. Values differ by
/// source and a missing concept is `null`; the *shape* is the contract. No key
/// from the shared set may go missing, and no undeclared key may appear.
#[cfg(test)]
pub fn assert_statusline_keys(json: &serde_json::Value) {
    let obj = json
        .as_object()
        .expect("statusline --json must be an object");
    for key in STATUSLINE_KEYS {
        assert!(
            obj.contains_key(key),
            "statusline JSON dropped shared key {key:?}"
        );
    }
    for key in obj.keys() {
        assert!(
            STATUSLINE_KEYS.contains(&key.as_str())
                || STATUSLINE_EXTRA_KEYS.contains(&key.as_str()),
            "statusline JSON grew an undeclared key {key:?}"
        );
    }
}

/// Output format for the report tables. JSON and CSV are machine-readable
/// (never colored); `Table` honors the caller's color decision.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fmt {
    Table,
    Json,
    Csv,
}

/// RFC 4180 field: quote when it holds a comma, quote, or newline. Shared with
/// ocuse's reports, so neither side hand-rolls quoting.
pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// All token columns incl. cache read + write — the displayed "Tokens" total
/// must not silently drop cache-write spend.
fn tokens(t: &crate::reports::Totals) -> u64 {
    t.usage.input_tokens
        + t.usage.output_tokens
        + t.usage.cache_read_tokens
        + t.usage.cache_write_tokens
}

pub fn bar(pct: f64, width: usize, ascii: bool, colors: bool) -> String {
    let filled = ((pct / 100.0).clamp(0.0, 1.0) * width as f64).round() as usize;
    let (full, empty) = if ascii { ("#", "-") } else { ("━", "╱") };
    if !colors {
        return format!(
            "{pct:>5.1}% {}{}",
            full.repeat(filled),
            empty.repeat(width - filled)
        );
    }
    let color = color_for(pct);
    format!(
        "{color}{pct:>5.1}%{} {}{}{}",
        RESET,
        full.repeat(filled),
        DIM,
        empty.repeat(width - filled)
    )
}

fn pct_of(w: &Option<(f64, f64)>) -> f64 {
    match w {
        Some((u, c)) if *c > 0.0 => u / c * 100.0,
        _ => 0.0,
    }
}

// ---- frame primitives (shared by the five dashboards through `frame`) ----

/// A server-supplied percentage, verbatim: `53`, never `53.0`. The server's
/// own precision is the contract, so nothing is rounded, padded or re-scaled
/// here; a fractional value keeps its fraction (`53.5`).
pub fn pct_verbatim(pct: f64) -> String {
    format!("{pct}")
}

/// A locally computed percentage: one decimal, multiply-rounded before
/// formatting. `{:.1}` alone is half-to-even and drifts from the JS port at
/// exact `.x5` ties (`2.25` prints `2.2` where `Math.round` gives `2.3`).
pub fn pct_local(pct: f64) -> String {
    format!("{:.1}", (pct * 10.0).round() / 10.0)
}

/// Thousands-grouped count: `45,000`, and one decimal only when the value has
/// one (`13,053.5`). Tokens, credits, AFP and request counts all print through
/// this so a unit never switches formats between the cap and the used half.
pub fn grouped(v: f64) -> String {
    let tenths = (v.abs() * 10.0).round() as u64;
    let sign = if v < 0.0 && tenths > 0 { "-" } else { "" };
    let whole = (tenths / 10).to_string();
    let mut digits = String::with_capacity(whole.len() + whole.len() / 3);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            digits.push(',');
        }
        digits.push(c);
    }
    match tenths % 10 {
        0 => format!("{sign}{digits}"),
        frac => format!("{sign}{digits}.{frac}"),
    }
}

/// Gauge glyph count for a frame `width` columns wide: the brief's
/// `min(bar_width, 30, (width-2)/3)`, or `None` below 8 glyphs. A shorter bar
/// says nothing a percentage does not already say, so it is dropped instead of
/// drawn as a stub.
pub fn gauge_width(width: usize, bar_width: usize) -> Option<usize> {
    let w = bar_width.min(30).min(width.saturating_sub(2) / 3);
    (w >= 8).then_some(w)
}

/// Gauge glyphs for an already-formatted percentage: `width` glyphs, filled
/// proportionally. ASCII mode uses `#`/`-`; colour paints the filled run with
/// `color_for` and leaves the remainder dim, closed with a reset so a gauge
/// never leaks its style into the next row.
pub fn pct_gauge(pct: f64, width: usize, ascii: bool, colors: bool) -> String {
    let filled = ((pct / 100.0).clamp(0.0, 1.0) * width as f64).round() as usize;
    let (full, empty) = if ascii { ("#", "-") } else { ("━", "╱") };
    if !colors {
        return format!("{}{}", full.repeat(filled), empty.repeat(width - filled));
    }
    format!(
        "{}{}{}{}{}",
        color_for(pct),
        full.repeat(filled),
        DIM,
        empty.repeat(width - filled),
        RESET
    )
}

/// What a statusline can show. Fields map 1:1 to template placeholders.
pub struct StatusData<'a> {
    pub plan: &'a str,
    pub monthly_remaining: f64,
    pub monthly_cap: f64,
    pub five_hour: &'a Option<(f64, f64)>,
    pub weekly: &'a Option<(f64, f64)>,
    /// Pre-rendered "on pace to hit cap in …" text, if a pace warning applies.
    pub five_hour_eta: Option<String>,
    pub weekly_eta: Option<String>,
    pub bar_width: usize,
    pub colors: bool,
    pub ascii: bool,
}

/// Template placeholders (case-insensitive):
///   {plan}          plan name
///   {credits}       remaining monthly credits ($x.xx)
///   {cap}           monthly cap ($x.xx)
///   {credits_bar}   monthly usage bar (used%)
///   {5h_bar}        5-hour window bar
///   {5h_pct}        5-hour used %
///   {5h_used} {5h_cap}
///   {5h_eta}        5-hour pace ETA ("on pace to hit cap in 2h 3m") or empty
///   {wk_bar}        weekly bar
///   {wk_pct} {wk_used} {wk_cap}
///   {wk_eta}        weekly pace ETA or empty
///   | or newline    segment separators
/// Unknown placeholders are dropped. Plain text passes through.
pub fn render_statusline(tpl: &str, d: &StatusData) -> String {
    render_template(tpl, |key| placeholder(key, d))
}

/// Neutral `{key}` template engine, shared by cmduse's statusline and ocuse's:
/// literal text passes through, each `{key}` is replaced by `resolve(key)`
/// (lower-cased), a `{` with no closing brace is emitted verbatim, and `|` /
/// newlines are literal separators. An unknown key resolves to whatever
/// `resolve` returns (the statusline drops it by returning an empty string).
pub fn render_template(tpl: &str, resolve: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = tpl;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                let key = after[..end].to_lowercase();
                out.push_str(&resolve(&key));
                rest = &after[end + 1..];
            }
            None => {
                // no closing brace: emit rest verbatim
                out.push('{');
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn placeholder(key: &str, d: &StatusData) -> String {
    let bar = |p: f64| bar(p, d.bar_width, d.ascii, d.colors);
    match key {
        "plan" => d.plan.to_string(),
        "credits" => {
            if d.colors {
                format!("{CYAN}{}{RESET}", money(d.monthly_remaining))
            } else {
                money(d.monthly_remaining)
            }
        }
        "cap" => money(d.monthly_cap),
        "credits_bar" => {
            let pct = if d.monthly_cap > 0.0 {
                (d.monthly_cap - d.monthly_remaining) / d.monthly_cap * 100.0
            } else {
                0.0
            };
            bar(pct)
        }
        "5h_bar" => bar(pct_of(d.five_hour)),
        "5h_pct" => format!("{:.1}%", pct_of(d.five_hour)),
        "5h_used" => money(d.five_hour.map(|(u, _)| u).unwrap_or(0.0)),
        "5h_cap" => money(d.five_hour.map(|(_, c)| c).unwrap_or(0.0)),
        "5h_eta" => d.five_hour_eta.clone().unwrap_or_default(),
        "wk_bar" => bar(pct_of(d.weekly)),
        "wk_pct" => format!("{:.1}%", pct_of(d.weekly)),
        "wk_used" => money(d.weekly.map(|(u, _)| u).unwrap_or(0.0)),
        "wk_cap" => money(d.weekly.map(|(_, c)| c).unwrap_or(0.0)),
        "wk_eta" => d.weekly_eta.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

// ---- tables ----

fn totals_json(t: &crate::reports::Totals) -> serde_json::Value {
    serde_json::json!({
        "requests": t.requests,
        "tokensIn": t.usage.input_tokens,
        "tokensOut": t.usage.output_tokens,
        "cacheRead": t.usage.cache_read_tokens,
        "cacheWrite": t.usage.cache_write_tokens,
        "costUsd": t.usage.cost_usd,
    })
}

/// serde_json Map from sorted (key, Totals) pairs — keys are escaped.
fn totals_map<'a, I>(items: I) -> serde_json::Map<String, serde_json::Value>
where
    I: Iterator<Item = (&'a String, &'a crate::reports::Totals)>,
{
    items.map(|(k, t)| (k.clone(), totals_json(t))).collect()
}

fn table_header(colors: bool) -> String {
    let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
    format!(
        " {b}{:<12}{r} {:>6} {:>10} {:>10} {:>10} {:>10} {:>10}\n",
        "Day", "Reqs", "In", "Out", "Cache rd", "Cache wr", "Cost"
    )
}

fn table_row(day: &str, t: &crate::reports::Totals, dim: bool) -> String {
    let (d_open, d_close): (&str, &str) = if dim { (DIM, RESET) } else { ("", "") };
    format!(
        " {d_open}{:<12}{d_close} {:>6} {:>10} {:>10} {:>10} {:>10} {:>10}\n",
        day,
        compact(t.requests),
        compact(t.usage.input_tokens),
        compact(t.usage.output_tokens),
        compact(t.usage.cache_read_tokens),
        compact(t.usage.cache_write_tokens),
        money(t.usage.cost_usd),
    )
}

/// The one-line tail a capped table ends with: `total` is how many rows the table
/// would have carried, `shown` how many it did. Nothing trimmed means no line,
/// and the machine formats never reach here (they never trim).
fn more_tail(total: usize, shown: usize, colors: bool) -> String {
    if total <= shown {
        return String::new();
    }
    let (d, dr) = if colors { (DIM, RESET) } else { ("", "") };
    format!(" {d}… {} more{dr}\n", total - shown)
}

/// Daily usage table (local or account scope). JSON key and heading differ.
/// `days` keeps the newest N buckets and `rows` caps what is printed; the
/// newest `rows` survive, because a daily table trimmed from the bottom would
/// hide the days a reader looks at first.
#[allow(clippy::too_many_arguments)]
pub fn table(
    scope: &str,
    subtitle: &str,
    by_day: &crate::reports::ByDay,
    total: &crate::reports::Totals,
    days: Option<usize>,
    rows: usize,
    fmt: Fmt,
    colors: bool,
) -> String {
    match fmt {
        Fmt::Json => serde_json::json!({
            "scope": scope,
            // Same key every binary carries, so a consumer never branches on
            // which binary produced the report: the account API or this machine.
            "source": if scope == "account" { "command-code" } else { "local" },
            "total": totals_json(total),
            "days": totals_map(by_day.iter()),
        })
        .to_string(),
        Fmt::Csv => {
            let mut o =
                String::from("day,requests,tokens_in,tokens_out,cache_read,cache_write,cost_usd\n");
            for (day, t) in by_day {
                o.push_str(&format!(
                    "{},{},{},{},{},{},{:.2}\n",
                    csv_field(day),
                    t.requests,
                    t.usage.input_tokens,
                    t.usage.output_tokens,
                    t.usage.cache_read_tokens,
                    t.usage.cache_write_tokens,
                    t.usage.cost_usd,
                ));
            }
            o.push_str(&format!(
                "total,{},{},{},{},{},{:.2}\n",
                total.requests,
                total.usage.input_tokens,
                total.usage.output_tokens,
                total.usage.cache_read_tokens,
                total.usage.cache_write_tokens,
                total.usage.cost_usd,
            ));
            o
        }
        Fmt::Table => {
            let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colors { (DIM, RESET) } else { ("", "") };
            let mut o = format!(
                "{b}{}{r} {d}({subtitle}){dr}\n\n",
                if scope == "account" {
                    "Account usage"
                } else {
                    "Local usage"
                }
            );
            o.push_str(&table_header(colors));
            let day_count = by_day.len();
            let last_n = days.unwrap_or(usize::MAX);
            let window: Vec<_> = by_day
                .iter()
                .skip(day_count.saturating_sub(last_n))
                .collect();
            let shown = window.len().min(rows);
            for (day, t) in window.iter().skip(window.len() - shown) {
                o.push_str(&table_row(day, t, false));
            }
            o.push_str(&table_row("total", total, colors));
            o.push_str(&more_tail(window.len(), shown, colors));
            o
        }
    }
}

/// Hourly account usage table. `rows` caps the table (newest hours survive);
/// the machine formats carry every bucket.
pub fn hourly_table(
    rows: &[(String, crate::reports::Totals)],
    fmt: Fmt,
    source: &str,
    colors: bool,
    cap: usize,
) -> String {
    match fmt {
        Fmt::Json => {
            // Same envelope as the day table and as ocuse/arkuse: `total` sums the
            // buckets, so a consumer reads one shape on every binary.
            let mut total = crate::reports::Totals::default();
            for (_, t) in rows {
                total.merge(t);
            }
            serde_json::json!({
                "scope": "hourly",
                "source": source.replace(' ', "-"),
                "total": totals_json(&total),
                "hours": totals_map(rows.iter().map(|(h, t)| (h, t))),
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut o = String::from("hour,requests,tokens_in,tokens_out,cost_usd\n");
            for (h, t) in rows {
                o.push_str(&format!(
                    "{},{},{},{},{:.2}\n",
                    csv_field(h),
                    t.requests,
                    t.usage.input_tokens,
                    t.usage.output_tokens,
                    t.usage.cost_usd,
                ));
            }
            o
        }
        Fmt::Table => {
            let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colors { (DIM, RESET) } else { ("", "") };
            let mut o = format!("{b}Usage by hour{r} {d}({source}){dr}\n\n");
            o.push_str(&format!(
                " {b}{:<14}{r} {:>6} {:>10} {:>10} {:>10}\n",
                "Hour", "Reqs", "In", "Out", "Cost"
            ));
            let shown = rows.len().min(cap);
            for (h, t) in rows.iter().skip(rows.len() - shown) {
                o.push_str(&format!(
                    " {:<14} {:>6} {:>10} {:>10} {:>10}\n",
                    h,
                    compact(t.requests),
                    compact(t.usage.input_tokens),
                    compact(t.usage.output_tokens),
                    money(t.usage.cost_usd),
                ));
            }
            o.push_str(&more_tail(rows.len(), shown, colors));
            o
        }
    }
}

/// Rows in the order the other two binaries print them: biggest spend first,
/// name as the tiebreak. A `BTreeMap` iterates alphabetically, which buried the
/// top spender — `ocuse` and `arkuse` have always sorted by spend.
fn by_spend<'a, M>(map: &'a M) -> Vec<(&'a String, &'a crate::reports::Totals)>
where
    &'a M: IntoIterator<Item = (&'a String, &'a crate::reports::Totals)>,
{
    let mut rows: Vec<_> = map.into_iter().collect();
    rows.sort_by(|a, b| {
        b.1.usage
            .cost_usd
            .total_cmp(&a.1.usage.cost_usd)
            .then_with(|| a.0.cmp(b.0))
    });
    rows
}

/// `rows` caps the table only: the machine formats (`--json`/`--csv`) always
/// carry every row, because a report is data and truncating it would silently
/// change what a consumer reads. `usize::MAX` (and `--rows 0`) means all.
pub fn project_table(
    by_project: &crate::reports::ByProject,
    fmt: Fmt,
    colors: bool,
    rows: usize,
) -> String {
    match fmt {
        Fmt::Json => {
            // `sessions` is the shared key (ocuse/arkuse emit it); `projects` stays
            // as the alias this binary has always written.
            let rows = totals_map(by_project.iter());
            serde_json::json!({
                "scope": "local",
                "source": "local",
                "sessions": rows.clone(),
                "projects": rows,
            })
            .to_string()
        }
        Fmt::Csv => {
            let mut o = String::from("project,requests,tokens,cost_usd\n");
            for (p, t) in by_spend(by_project) {
                o.push_str(&format!(
                    "{},{},{},{:.2}\n",
                    csv_field(p),
                    t.requests,
                    tokens(t),
                    t.usage.cost_usd,
                ));
            }
            o
        }
        Fmt::Table => {
            let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
            let mut o = format!("\n{b}By project{r}\n");
            o.push_str(&format!(
                " {b}{:<32}{r} {:>6} {:>10} {:>10}\n",
                "Project", "Reqs", "Tokens", "Cost"
            ));
            for (p, t) in by_spend(by_project).into_iter().take(rows) {
                o.push_str(&format!(
                    " {:<32} {:>6} {:>10} {:>10}\n",
                    p,
                    compact(t.requests),
                    compact(tokens(t)),
                    money(t.usage.cost_usd),
                ));
            }
            if by_project.len() > rows {
                o.push_str(&more_tail(by_project.len(), rows, colors));
            }
            o
        }
    }
}

pub fn model_table(
    by_model: &crate::reports::ByModel,
    fmt: Fmt,
    colors: bool,
    since: Option<&str>,
    rows: usize,
) -> String {
    match fmt {
        Fmt::Json => serde_json::json!({
            "source": "local",
            "scope": "local",
            "since": since,
            // Epoch ms beside the ISO string: ocuse/arkuse carry `sinceMs` only, and
            // one name per concept is the parity rule. `since` stays for mpc.
            "sinceMs": since.and_then(cmduse_core::dates::parse_iso_utc),
            "models": totals_map(by_model.iter()),
        })
        .to_string(),
        Fmt::Csv => {
            let mut o = String::from("model,requests,tokens,cost_usd\n");
            for (m, t) in by_spend(by_model) {
                o.push_str(&format!(
                    "{},{},{},{:.2}\n",
                    csv_field(m),
                    t.requests,
                    tokens(t),
                    t.usage.cost_usd,
                ));
            }
            o
        }
        Fmt::Table => {
            let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colors { (DIM, RESET) } else { ("", "") };
            let mut o = format!("\n{b}By model{r}\n");
            o.push_str(&format!(
                " {b}{:<32}{r} {:>6} {:>10} {:>10}\n",
                "Model", "Reqs", "Tokens", "Cost"
            ));
            let total_cost: f64 = by_model.values().map(|t| t.usage.cost_usd).sum();
            for (m, t) in by_spend(by_model).into_iter().take(rows) {
                let share = if total_cost > 0.0 {
                    format!(" {d}{:>5.1}%{dr}", t.usage.cost_usd / total_cost * 100.0)
                } else {
                    String::new()
                };
                o.push_str(&format!(
                    " {:<32} {:>6} {:>10} {:>10}{share}\n",
                    m,
                    compact(t.requests),
                    compact(tokens(t)),
                    money(t.usage.cost_usd),
                ));
            }
            if by_model.len() > rows {
                o.push_str(&more_tail(by_model.len(), rows, colors));
            }
            o
        }
    }
}

/// One model's figures from the local report. `ocuse model <id>` and
/// `arkuse model <id>` have had this since they gained a `model` positional;
/// without it `cmduse model <id>` was the family's one missing capability.
pub fn model_detail(
    by_model: &crate::reports::ByModel,
    id: &str,
    fmt: Fmt,
    colors: bool,
    since: Option<&str>,
) -> String {
    let hit = by_model.get_key_value(id);
    let total: f64 = by_model.values().map(|t| t.usage.cost_usd).sum();
    let share = |t: &crate::reports::Totals| {
        if total > 0.0 {
            t.usage.cost_usd / total * 100.0
        } else {
            0.0
        }
    };
    match fmt {
        Fmt::Json => match hit {
            None => {
                serde_json::json!({ "source": "local", "since": since, "model": null }).to_string()
            }
            Some((name, t)) => {
                let mut body = totals_json(t);
                body["id"] = serde_json::json!(name);
                body["share"] = serde_json::json!(share(t));
                serde_json::json!({ "source": "local", "since": since, "model": body }).to_string()
            }
        },
        Fmt::Csv => {
            let mut out = String::from("model,requests,tokens,cost_usd\n");
            if let Some((name, t)) = hit {
                out.push_str(&format!(
                    "{},{},{},{:.2}\n",
                    csv_field(name),
                    t.requests,
                    tokens(t),
                    t.usage.cost_usd,
                ));
            }
            out
        }
        Fmt::Table => {
            let (b, r) = if colors { (BOLD, RESET) } else { ("", "") };
            let (d, dr) = if colors { (DIM, RESET) } else { ("", "") };
            let Some((_, t)) = hit else {
                return format!("no local usage for {id} in this window\n");
            };
            let mut o = format!("\n{b}{id}{r} {d}(local logs){dr}\n");
            o.push_str(&format!("  window    {}\n", since_label(since)));
            o.push_str(&format!("  requests  {}\n", compact(t.requests)));
            o.push_str(&format!(
                "  tokens    {} ({} in / {} out)\n",
                compact(tokens(t)),
                compact(t.usage.input_tokens),
                compact(t.usage.output_tokens),
            ));
            if t.usage.cache_read_tokens + t.usage.cache_write_tokens > 0 {
                o.push_str(&format!(
                    "  cache     {} read / {} written\n",
                    compact(t.usage.cache_read_tokens),
                    compact(t.usage.cache_write_tokens),
                ));
            }
            o.push_str(&format!("  cost      {}\n", money(t.usage.cost_usd)));
            if total > 0.0 {
                o.push_str(&format!(
                    "  share     {:.1}% of the window's spend\n",
                    share(t)
                ));
            }
            o
        }
    }
}

/// The window line every detail view prints: the pinned instant when there is
/// one, the all-time default otherwise.
fn since_label(since: Option<&str>) -> String {
    match since {
        Some(s) => format!("from {s}"),
        None => "all local logs".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports::{ByModel, ByProject, Totals, Usage};

    #[test]
    fn model_detail_prints_one_row_its_share_and_the_window() {
        let mut by: ByModel = ByModel::new();
        by.insert(
            "zai-org/GLM-5.2".into(),
            Totals {
                requests: 4,
                usage: Usage {
                    input_tokens: 1_000,
                    output_tokens: 500,
                    cache_read_tokens: 2_000,
                    cache_write_tokens: 0,
                    cost_usd: 3.0,
                },
            },
        );
        by.insert(
            "other".into(),
            Totals {
                requests: 1,
                usage: Usage {
                    cost_usd: 1.0,
                    ..Default::default()
                },
            },
        );
        let text = model_detail(&by, "zai-org/GLM-5.2", Fmt::Table, false, None);
        assert!(text.contains("zai-org/GLM-5.2 (local logs)"), "{text}");
        assert!(text.contains("3.5K (1.0K in / 500 out)"), "{text}");
        assert!(text.contains("2.0K read / 0 written"), "{text}");
        assert!(text.contains("75.0% of the window's spend"), "{text}");
        let text = model_detail(
            &by,
            "zai-org/GLM-5.2",
            Fmt::Table,
            false,
            Some("2026-08-27T00:00:00Z"),
        );
        assert!(text.contains("from 2026-08-27T00:00:00Z"), "{text}");
        // An id the window never saw is a message, not an empty frame.
        let text = model_detail(&by, "nope", Fmt::Table, false, None);
        assert_eq!(text, "no local usage for nope in this window\n");
        let v: serde_json::Value =
            serde_json::from_str(&model_detail(&by, "other", Fmt::Json, false, None)).unwrap();
        assert_eq!(v["model"]["costUsd"], 1.0);
        assert_eq!(v["model"]["share"], 25.0);
        let csv = model_detail(&by, "other", Fmt::Csv, false, None);
        assert_eq!(csv.lines().count(), 2);
        assert_eq!(csv.lines().nth(1).unwrap(), "other,1,0,1.00");
    }

    #[test]
    fn tables_put_the_biggest_spender_first() {
        // ocuse and arkuse sort their reports by spend; cmduse's BTreeMap used
        // to iterate alphabetically, which buried the top spender under `z-ai`.
        let mut by: ByModel = ByModel::new();
        by.insert(
            "aaa-small".into(),
            Totals {
                requests: 1,
                usage: Usage {
                    cost_usd: 0.5,
                    ..Default::default()
                },
            },
        );
        by.insert(
            "zzz-big".into(),
            Totals {
                requests: 2,
                usage: Usage {
                    cost_usd: 9.5,
                    ..Default::default()
                },
            },
        );
        let text = model_table(&by, Fmt::Table, false, None, usize::MAX);
        let first_row = text.lines().nth(3).expect("header then a row");
        assert!(first_row.trim_start().starts_with("zzz-big"), "{text}");
        let csv = model_table(&by, Fmt::Csv, false, None, usize::MAX);
        assert!(csv.lines().nth(1).unwrap().starts_with("zzz-big"), "{csv}");
        // Same rule for the project table.
        let mut by_project = ByProject::new();
        by_project.insert(
            "a-project".into(),
            Totals {
                requests: 1,
                usage: Usage {
                    cost_usd: 0.5,
                    ..Default::default()
                },
            },
        );
        by_project.insert(
            "z-project".into(),
            Totals {
                requests: 2,
                usage: Usage {
                    cost_usd: 9.5,
                    ..Default::default()
                },
            },
        );
        let text = project_table(&by_project, Fmt::Table, false, usize::MAX);
        assert!(
            text.lines()
                .nth(3)
                .unwrap()
                .trim_start()
                .starts_with("z-project"),
            "{text}"
        );
    }

    #[test]
    fn project_json_escapes_keys() {
        let mut by: ByProject = ByProject::new();
        let t = Totals {
            requests: 1,
            usage: Usage {
                cost_usd: 0.5,
                ..Default::default()
            },
        };
        by.insert("we\"ird\\name".into(), t);
        let out = project_table(&by, Fmt::Json, false, usize::MAX);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["projects"]["we\"ird\\name"]["requests"], 1);
    }

    #[test]
    fn csv_quotes_and_includes_cache_write() {
        let mut by: ByProject = ByProject::new();
        by.insert(
            "a,b".into(),
            Totals {
                requests: 2,
                usage: Usage {
                    input_tokens: 10,
                    output_tokens: 20,
                    cache_read_tokens: 30,
                    cache_write_tokens: 40,
                    cost_usd: 1.5,
                },
            },
        );
        let out = project_table(&by, Fmt::Csv, false, usize::MAX);
        assert_eq!(
            out,
            "project,requests,tokens,cost_usd\n\"a,b\",2,100,1.50\n"
        );
    }

    #[test]
    fn rows_cap_trims_the_table_and_never_the_machine_formats() {
        // `--rows` is a display cap: `cmduse model/session --rows N` must not
        // silently truncate `--json`, or a consumer reads a short report as the
        // whole period.
        let mut by: ByProject = ByProject::new();
        for name in ["a", "b", "c"] {
            by.insert(
                name.into(),
                Totals {
                    requests: 1,
                    ..Default::default()
                },
            );
        }
        let table = project_table(&by, Fmt::Table, false, 1);
        assert!(table.contains("… 2 more"), "{table}");
        let json = project_table(&by, Fmt::Json, false, 1);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["projects"].as_object().unwrap().len(), 3);
        let csv = project_table(&by, Fmt::Csv, false, 1);
        assert_eq!(csv.lines().count(), 4, "header + every row: {csv}");
    }

    /// `daily` and `hourly` share this renderer, so one test covers both: the
    /// newest buckets survive a cap, the tail says how many were withheld, and
    /// the machine formats keep every bucket.
    #[test]
    fn bucket_tables_trim_and_the_machine_formats_stay_complete() {
        let mut by: crate::reports::ByDay = crate::reports::ByDay::new();
        for day in ["2026-11-01", "2026-11-02", "2026-11-03", "2026-11-04"] {
            by.insert(
                day.into(),
                Totals {
                    requests: 1,
                    ..Default::default()
                },
            );
        }
        let total = crate::reports::sum_days(&by);
        let capped = table("local", "t", &by, &total, None, 2, Fmt::Table, false);
        assert!(
            capped.contains("2026-11-03") && capped.contains("2026-11-04"),
            "{capped}"
        );
        assert!(
            !capped.contains("2026-11-01"),
            "newest rows survive: {capped}"
        );
        assert!(capped.contains("… 2 more"), "{capped}");
        let json: serde_json::Value = serde_json::from_str(&table_json(&by, &total, 2)).unwrap();
        assert_eq!(json["days"].as_object().unwrap().len(), 4, "json keeps all");
        // Nothing trimmed, no tail.
        let full = table(
            "local",
            "t",
            &by,
            &total,
            None,
            usize::MAX,
            Fmt::Table,
            false,
        );
        assert!(!full.contains("more"), "{full}");

        let hours: Vec<(String, Totals)> = (0..4)
            .map(|i| (format!("2026-11-04 0{i}:00"), Totals::default()))
            .collect();
        let hourly = hourly_table(&hours, Fmt::Table, "local", false, 1);
        assert!(
            hourly.contains("03:00") && !hourly.contains("00:00"),
            "{hourly}"
        );
        assert!(hourly.contains("… 3 more"), "{hourly}");
        let json: serde_json::Value =
            serde_json::from_str(&hourly_table(&hours, Fmt::Json, "local", false, 1)).unwrap();
        assert_eq!(json["hours"].as_object().unwrap().len(), 4);
        let csv = hourly_table(&hours, Fmt::Csv, "local", false, 1);
        assert_eq!(csv.lines().count(), 5, "header + every hour: {csv}");
    }

    /// The daily JSON envelope on its own, so the completeness assertion above
    /// cannot pass by reading a table it never asked for.
    fn table_json(by: &crate::reports::ByDay, total: &Totals, rows: usize) -> String {
        table("local", "t", by, total, None, rows, Fmt::Json, false)
    }

    #[test]
    fn table_rows_include_cache_write_column() {
        let by: crate::reports::ByDay = [(
            "2026-09-27".to_string(),
            Totals {
                requests: 1,
                usage: Usage {
                    input_tokens: 1,
                    output_tokens: 2,
                    cache_read_tokens: 3,
                    cache_write_tokens: 4,
                    cost_usd: 0.1,
                },
            },
        )]
        .into_iter()
        .collect();
        let total = crate::reports::sum_days(&by);
        let out = table(
            "local",
            "test",
            &by,
            &total,
            None,
            usize::MAX,
            Fmt::Table,
            false,
        );
        assert!(out.contains("Cache wr"));
        assert!(out.contains(" 4 "));
    }
}
