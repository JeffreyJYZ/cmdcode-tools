// MCP stdio server for vuse — the same JSON-RPC profile the other four speak
// (initialize / ping / tools/list / tools/call), and the same seven tools:
// usage, plans, models, daily, hourly, session, model. A host that already drives
// cmduse can drive this one with no change but the tier names.
//
// Read-only: it reads `opencode.db`, the `pi`/`dsh` logs and the baked catalogue.
// The `vercel-token-pass` CLI's meter is resolved once by the caller (the CLI's rule: one
// fetch per run, not one per tool call) and handed in, so a `usage` call shows the
// same rows the dashboard does — and the same reason when the CLI could not answer.
//
// Two source-forced facts shape every tool: the plan has **one** window (monthly),
// so the 5-hour and weekly figures are absent rather than zero; and the provider
// never reports a cache write, so `cache_write` is absent rather than zero. Both
// travel through `vuse::render`/`vuse::report`, which already hold that line, so a
// tool body can never re-invent either.
use crate::vuse::status::Source;
use crate::vuse::{args, render, report, store, window};
use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2025-06-18";

/// What every tool call needs, resolved once by the caller — the per-run settings
/// plus the meter it already fetched. Bundled rather than passed positionally so
/// adding a source does not grow every signature in the file.
#[derive(Clone, Copy)]
pub struct Settings<'a> {
    pub days: i64,
    pub tz_secs: i64,
    pub colour: bool,
    /// The tier this run measures against (`--plan`, else the meter's own code).
    pub tier: &'a str,
    /// `--period-start`, when the caller pinned one.
    pub period_start: Option<i64>,
    /// The server meter, or the named reason there is none. Always present: an
    /// unavailable meter is a `Source` variant, never a missing field.
    pub meter: &'a Source,
}

/// Serve stdin -> stdout until the host closes the pipe.
pub fn serve(settings: Settings) {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue; // not JSON: ignore, a host bug shouldn't kill the server
        };
        if let Some(response) = handle(&msg, &settings) {
            if writeln!(out, "{response}").is_err() {
                break; // stdout closed: host is gone
            }
            out.flush().ok();
        }
    }
}

/// One message in, one response out; `None` for notifications (no `id`).
pub fn handle(msg: &Value, settings: &Settings) -> Option<Value> {
    let method = msg.get("method")?.as_str()?;
    let id = msg.get("id")?;
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": msg
                .pointer("/params/protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "vuse", "version": env!("CARGO_PKG_VERSION") },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => tool_call(msg, settings),
        other => Err((-32601, format!("method not found: {other}"))),
    };
    Some(match result {
        Ok(value) => json!({ "jsonrpc": "2.0", "id": id, "result": value }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": code, "message": message },
        }),
    })
}

fn tool_call(msg: &Value, settings: &Settings) -> Result<Value, (i64, String)> {
    let Settings {
        days,
        tz_secs,
        colour,
        tier,
        period_start,
        meter,
    } = *settings;
    let name = msg
        .pointer("/params/name")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let args = msg
        .pointer("/params/arguments")
        .cloned()
        .unwrap_or(json!({}));
    let number =
        |key: &str, fallback: i64| args.get(key).and_then(|v| v.as_i64()).unwrap_or(fallback);
    // `--tz` per call: the bucket offset is the one thing a caller routinely wants
    // different from the server's flag.
    let tz = match args.get("tz").and_then(|v| v.as_str()) {
        None => tz_secs,
        Some(s) => crate::cli::parse_tz(s).ok_or((
            -32602,
            "tz needs an offset like +05:30 or -08:00".to_string(),
        ))?,
    };
    // Rows to list: `rows` (the CLI flag's name), `limit` still accepted by the
    // siblings, and no cap means every row.
    let rows_cap = |fallback: usize| -> usize {
        match args
            .get("rows")
            .or_else(|| args.get("limit"))
            .and_then(|v| v.as_u64())
        {
            Some(0) | None => fallback,
            Some(n) => n as usize,
        }
    };
    // `since` pins the read window exactly, as in the CLI.
    let since_ms = match args.get("since").and_then(|v| v.as_str()) {
        None => None,
        Some(s) => Some(cmduse_core::dates::parse_iso_utc(s).ok_or((
            -32602,
            format!("since needs an ISO-8601 instant, got '{s}'"),
        ))? as i64),
    };
    // The tier may be overridden per call; it defaults to the server's flag.
    let tier_id = args
        .get("plan")
        .and_then(|v| v.as_str())
        .unwrap_or(tier)
        .to_string();
    // A tier this build cannot price would silently mis-state every derived
    // credit figure, so it is refused by name rather than measured at a guess.
    if !args::known_tier(&tier_id) {
        return Err((
            -32602,
            format!(
                "plan must be one of: {} (got {tier_id})",
                args::TIERS.join(", ")
            ),
        ));
    }
    let now_ms = window::now_ms();

    // The dashboard's period, resolved the same way the CLI resolves it: a pinned
    // start or `since` outranks the server, and a missing meter falls back to the
    // labelled calendar month.
    let period = window::resolve(meter.meter(), period_start, since_ms, now_ms);
    // `usage` reads the period it describes; the report arms take a read cutoff.
    // `model`/`session` keep their own `days`, so an explicit `days` widens the
    // window instead of only the read.
    let model_days = args.get("days").and_then(|v| v.as_i64());
    let model_start = match (since_ms, model_days) {
        (Some(ms), _) => Some(ms),
        (None, Some(_)) => Some(now_ms - number("days", days) * 86_400_000),
        (None, None) => Some(period.start_ms),
    };
    let report_since = since_ms
        .or_else(|| model_days.map(|d| now_ms - d.max(0) * 86_400_000))
        .unwrap_or(period.start_ms);
    let tz_label = if tz == 0 {
        "UTC".to_string()
    } else {
        format!("UTC{}", cmduse_core::dates::tz_offset_suffix(tz))
    };

    let text: String = match name {
        "usage" => {
            let report = store::read(Some(period.start_ms));
            let view = render::View {
                source: meter,
                report: &report,
                tier: &tier_id,
                period_start_ms: period.start_ms,
                period_end_ms: period.end_ms,
                period_label: period.source.as_str(),
                period_inferred: period.source.is_inferred(),
                now_ms,
                colour,
                rows: rows_cap(15),
                bar_width: render::DEFAULT_BAR_WIDTH,
            };
            render::dashboard(&view)
        }
        "plans" => render::plans_text(&tier_id, colour),
        "models" => {
            // `gated` is accepted for the family surface and ignored: the plan
            // prices models, it does not restrict which one may be called. The
            // models table prints every published rate either way.
            render::models_text(colour)
        }
        "daily" => report::bucket_text(
            now_ms,
            number("days", days) * 86_400_000,
            86_400_000,
            tz,
            &tz_label,
            colour,
            crate::report_render::Fmt::Table,
            rows_cap(usize::MAX),
        ),
        "hourly" => report::bucket_text(
            now_ms,
            number("hours", 24) * 3_600_000,
            3_600_000,
            tz,
            &tz_label,
            colour,
            crate::report_render::Fmt::Table,
            rows_cap(usize::MAX),
        ),
        "session" => report::session_text(
            Some(report_since),
            rows_cap(usize::MAX),
            colour,
            crate::report_render::Fmt::Table,
        ),
        "model" => report::model_report(
            args.get("id").and_then(|v| v.as_str()),
            args.get("since").and_then(|v| v.as_str()),
            model_start,
            rows_cap(usize::MAX),
            colour,
            crate::report_render::Fmt::Table,
        ),
        _ => {
            return Ok(json!({
                "content": [{ "type": "text", "text": format!("unknown tool: {name}") }],
                "isError": true,
            }))
        }
    };
    Ok(json!({ "content": [{ "type": "text", "text": text }] }))
}

fn tools() -> Value {
    json!([
        { "name": "usage", "description": "Vercel Token Pass usage: the server's monthly allowance and 5-hour window when active, beside this machine's local token attribution and estimated allowance usage.", "inputSchema": { "type": "object", "properties": { "plan": { "type": "string", "description": "Token Pass tier: token-pass (default) or token-pass-plus" } } } },
        { "name": "plans", "description": "The Vercel Token Pass tiers (Token Pass $5, Token Pass Plus $20), monthly allowance, 5-hour window and featured model rates and multipliers.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "models", "description": "Featured Token Pass model rates: USD per 1M input, cached input and output tokens, Token Pass and Plus multipliers, and equivalent list-price coverage. gated is accepted and ignored.", "inputSchema": { "type": "object", "properties": { "plan": { "type": "string", "description": "Token Pass tier: token-pass (default) or token-pass-plus" }, "gated": { "type": "boolean", "description": "accepted for the family surface; this source lists the featured set only" } } } },
        { "name": "daily", "description": "Tokens and estimated Token Pass allowance cost per day.", "inputSchema": { "type": "object", "properties": { "days": { "type": "integer", "description": "days of history (default 120)" }, "tz": { "type": "string", "description": "UTC offset for the day buckets, e.g. +05:30" } } } },
        { "name": "hourly", "description": "Tokens and estimated Token Pass allowance cost per hour.", "inputSchema": { "type": "object", "properties": { "hours": { "type": "integer", "description": "hours of history (default 24)" }, "tz": { "type": "string", "description": "UTC offset for the hour buckets, e.g. -08:00" } } } },
        { "name": "session", "description": "Tokens and estimated Token Pass allowance cost per opencode session, biggest spend first.", "inputSchema": { "type": "object", "properties": { "since": { "type": "string", "description": "ISO-8601 instant to count from, e.g. 2026-08-27T00:00:00Z" }, "days": { "type": "integer", "description": "days back (used when since is absent)" }, "rows": { "type": "integer", "description": "sessions to list (0 = every row)" } } } },
        { "name": "model", "description": "One featured model's local tokens and estimated Token Pass allowance cost for the period; without id, the whole period table.", "inputSchema": { "type": "object", "properties": { "id": { "type": "string", "description": "model id, e.g. deepseek/deepseek-v4.1-flash (omit for the table)" }, "plan": { "type": "string", "description": "Token Pass tier: token-pass (default) or token-pass-plus" }, "since": { "type": "string", "description": "ISO-8601 instant to count from" }, "days": { "type": "integer", "description": "days back (used when since is absent)" }, "rows": { "type": "integer", "description": "table rows to list (0 = every row)" } } } },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vuse::status::{Meter, Unavailable};

    fn settings() -> Settings<'static> {
        Settings {
            days: 120,
            tz_secs: 0,
            colour: false,
            tier: args::DEFAULT_TIER,
            period_start: None,
            // No CLI: the tests never shell out, so the meter is the named reason
            // and the local attribution is what the fixtures below read.
            meter: &UNAVAILABLE,
        }
    }

    const UNAVAILABLE: Source = Source::Unavailable(Unavailable::Disabled);

    fn call(method: &str, params: Value, id: i64) -> Value {
        handle(
            &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
            &settings(),
        )
        .expect("notification")
    }

    fn with_meter() -> Source {
        Source::Http(Box::new(Meter {
            tier: "token-pass".into(),
            tier_name: "Token Pass".into(),
            status: "active".into(),
            used_pct: 2.2,
            remaining_pct: 97.8,
            reset_at: Some(window::parse_day("2027-01-02").unwrap()),
            resets_at_iso: None,
            period_start: Some(window::parse_day("2026-12-02").unwrap()),
            period_end: Some(window::parse_day("2027-01-02").unwrap()),
            windows: vec![],
            granted_usd: Some(5.0),
            remaining_usd: Some(4.9),
            gateway_balance_usd: 0.0,
            total_used_usd: 0.0,
            window: None,
        }))
    }

    #[test]
    fn initialize_negotiates_the_client_version() {
        let r = call("initialize", json!({ "protocolVersion": "2025-03-26" }), 1);
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], "vuse");
    }

    #[test]
    fn unknown_method_is_jsonrpc_error() {
        let r = call("resources/list", json!({}), 2);
        assert_eq!(r["error"]["code"], -32601);
    }

    #[test]
    fn unknown_tool_is_iserror_result_not_rpc_error() {
        let r = call("tools/call", json!({ "name": "nope", "arguments": {} }), 3);
        assert!(r.get("error").is_none());
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn tools_list_covers_every_command() {
        let r = call("tools/list", json!({}), 5);
        // Sorted set: fails if any MCP server's tool list drifts (cmduse, ocuse,
        // arkuse and oduse assert the same seven).
        let mut names: Vec<&str> = r["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["daily", "hourly", "model", "models", "plans", "session", "usage"]
        );
    }

    #[test]
    fn tool_arguments_are_the_family_surface() {
        let r = call("tools/list", json!({}), 40);
        let tools = &r["result"]["tools"];
        let params = |name: &str| crate::mcp_tests::tool_params(tools, name);
        // The tier is the source's own axis, so `plan` rides the four tools that
        // read a tier. `gated` stays on `models` as an accepted no-op: the set is
        // the family's, and dropping it here would be the drift the shared test
        // exists to catch.
        assert_eq!(params("usage"), "plan");
        assert_eq!(params("plans"), "");
        assert_eq!(params("models"), "gated plan");
        assert_eq!(params("daily"), "days tz");
        assert_eq!(params("hourly"), "hours tz");
        assert_eq!(params("session"), "days rows since");
        assert_eq!(params("model"), "days id plan rows since");
    }

    #[test]
    fn no_eighth_tool_and_no_paid_tool() {
        // `vercel-token-pass` has a `paid` figure, but the shared set is seven and an
        // eighth tool would break every sibling's contract test at once.
        let r = call("tools/list", json!({}), 41);
        let tools = r["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 7);
        assert!(tools.iter().all(|t| t["name"] != "paid"));
    }

    #[test]
    fn models_is_the_catalogue_and_needs_no_store() {
        let r = call(
            "tools/call",
            json!({ "name": "models", "arguments": {} }),
            6,
        );
        assert!(r.get("error").is_none(), "{r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("deepseek-v4.1-flash-1017"), "{text}");
    }

    #[test]
    fn models_accepts_gated_without_narrowing() {
        // `gated` is the family surface, not a filter here: the same table comes
        // back either way, never an empty one.
        let plain = call(
            "tools/call",
            json!({ "name": "models", "arguments": {} }),
            60,
        );
        let gated = call(
            "tools/call",
            json!({ "name": "models", "arguments": { "gated": true } }),
            61,
        );
        assert_eq!(plain["result"]["content"], gated["result"]["content"]);
    }

    #[test]
    fn plans_is_the_tier_catalogue() {
        let r = call("tools/call", json!({ "name": "plans", "arguments": {} }), 7);
        assert!(r.get("error").is_none(), "{r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        // The table prints tier names, not ids, so the catalogue rather than the
        // flag vocabulary is what must be present.
        for tier in cmduse_core::vuse::plans() {
            assert!(
                text.contains(tier.name),
                "{} missing from: {text}",
                tier.name
            );
        }
        // Every tier publishes a granted allowance.
        assert!(text.contains("granted"), "{text}");
    }

    #[test]
    fn an_unknown_plan_is_invalid_params() {
        let r = call(
            "tools/call",
            json!({ "name": "usage", "arguments": { "plan": "nope" } }),
            8,
        );
        assert_eq!(r["error"]["code"], -32602, "{r}");
        assert!(r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("token-pass"));
    }

    #[test]
    fn a_bad_tz_is_invalid_params() {
        let r = call(
            "tools/call",
            json!({ "name": "daily", "arguments": { "tz": "mars" } }),
            9,
        );
        assert_eq!(r["error"]["code"], -32602);
    }

    #[test]
    fn a_bad_since_is_invalid_params() {
        let r = call(
            "tools/call",
            json!({ "name": "session", "arguments": { "since": "yesterday" } }),
            10,
        );
        assert_eq!(r["error"]["code"], -32602);
    }

    #[test]
    fn usage_states_the_reason_the_meter_is_missing() {
        // No CLI in the test: the frame must say why rather than print a bare
        // local figure that could be read as the plan's share.
        let r = call(
            "tools/call",
            json!({ "name": "usage", "arguments": {} }),
            11,
        );
        assert!(r.get("error").is_none(), "{r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("usage:"), "{text}");
        // An absent meter means no percentage at all — never `0%`.
        assert!(!text.contains("0% of"), "{text}");
    }

    #[test]
    fn usage_prints_the_servers_percentage_verbatim() {
        let settings = Settings {
            meter: &with_meter(),
            ..settings()
        };
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 12, "method": "tools/call",
                     "params": { "name": "usage", "arguments": {} } }),
            &settings,
        )
        .unwrap();
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        // The server said 2.2, so the frame says 2.2 — never a token-derived
        // recomputation, and never a second percentage beside it.
        assert!(text.contains("2.2% of"), "{text}");
        assert!(
            !text.contains("5h"),
            "no 5-hour window on this plan: {text}"
        );
        assert!(
            !text.contains("weekly"),
            "no weekly window on this plan: {text}"
        );
    }

    #[test]
    fn every_report_tool_answers_without_a_store() {
        // An absent store is not an error: the reports say the window is empty
        // rather than failing the tool call.
        for (name, arguments) in [
            ("daily", json!({ "days": 7 })),
            ("hourly", json!({ "hours": 6 })),
            ("session", json!({ "days": 7 })),
            ("model", json!({ "days": 7 })),
            ("model", json!({ "days": 7, "id": "unknown-model" })),
        ] {
            let r = call(
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
                13,
            );
            assert!(r.get("error").is_none(), "{name}: {r}");
            assert_ne!(r["result"]["isError"], true, "{name}: {r}");
            assert!(r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Vercel Token Pass"));
        }
    }

    #[test]
    fn a_pinned_tier_is_what_is_measured() {
        let settings = Settings {
            tier: "token-pass-plus",
            ..settings()
        };
        let r = handle(
            &json!({ "jsonrpc": "2.0", "id": 14, "method": "tools/call",
                     "params": { "name": "plans", "arguments": {} } }),
            &settings,
        )
        .unwrap();
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        // The live tier is marked; the rest are not. A per-call override must be
        // real, so the mark follows the resolved id rather than the default.
        assert!(
            text.contains("* Token Pass Plus") || text.contains("*Token Pass Plus"),
            "{text}"
        );
    }
}
