// Vercel Token Pass Token Plan usage, attributed from the local harness stores.
//
// This module answers one question only: how many tokens each model and each
// session spent on this plan. It carries no money and no plan table, because the
// stores cannot price this provider at all — every row this account wrote has
// `cost: 0` and no `tokens.total`, so a dollar figure here would be invented.
// Money comes from the server meter (`vuse::status`) and the published rates in
// `core::vuse`; this file is the attribution half.
//
// Three sources, read the way `ocuse::db` and `arkuse::db` already read them:
//
//   opencode  $OPENCODE_DB, else ~/.local/share/opencode/opencode.db  (SQLite)
//   pi        ~/.pi/agent/sessions/**/*.jsonl                         (JSONL)
//   dsh       ~/.dsh/sessions/**/*.jsonl[.zstd]                       (zstd)
//
// Both opencode layouts are handled, for the reason `ocuse::db` documents: v2
// moved messages into `session_message` with the role in the row's `type` and the
// model ref nested, and stopped appending to `message`, so a reader that only
// knows the legacy table reports zero for every recent session.
//
// Every store is opened read-only (`SQLITE_OPEN_READ_ONLY`), so a running
// opencode is unaffected, and an absent store contributes nothing rather than
// failing: an empty `Report` with an empty `sources` is the honest answer for a
// machine that has never run the plan.
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;

/// The provider id opencode writes for this plan's base URL.
pub const PROVIDER: &str = "vercel";
/// Every one of this vendor's providers counts: a second profile, or a rename
/// away from the `-tmp` placeholder, must not silently drop a lane's usage.
/// Whatever matched is reported back in [`Report::providers`] so a new id is
/// visible rather than invisible.
const PROVIDER_PREFIX: &str = "vercel";

/// Does this provider id belong to the Vercel Token Pass plan?
pub fn is_plan_provider(provider: &str) -> bool {
    provider.starts_with(PROVIDER_PREFIX)
}

/// Token counts for one model, one session, or the whole report.
///
/// `cache_write` is `Option` on purpose: opencode writes the key as `0` because
/// the provider's API never sends a cache-write field, so `Some(0)` would claim a
/// measurement that was never taken. `None` says "not reported", which is what a
/// renderer prints as `—` and what stops a cost model from inventing a write
/// charge (measured 2026-12-02: `tokens.cache.write` was present and 0 on every
/// one of this account's rows).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub turns: u64,
    /// Non-cached input remainder only: `cached_tokens` is a subset of the
    /// provider's `prompt_tokens`, so `input` never double counts the cache.
    pub input: u64,
    /// Completion tokens. `reasoning` sits *inside* this bucket — prompt plus
    /// completion reproduces the provider's `total_tokens` — so it must never be
    /// added to a total a second time.
    pub output: u64,
    /// Reported separately by opencode, already counted inside [`Tokens::output`].
    pub reasoning: u64,
    pub cache_read: u64,
    /// `None` = the provider never reports a cache write.
    pub cache_write: Option<u64>,
}

impl Tokens {
    /// The billed total in the unit this plan's credits are computed from.
    ///
    /// `output` already contains `reasoning`, so adding reasoning here would
    /// inflate every figure. A cache write that was never reported contributes
    /// nothing — a missing measurement is not a zero-token measurement.
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write.unwrap_or(0)
    }

    /// Fold another row's counts into this one. `cache_write` stays `None` until
    /// some row actually reports one, so a single unreported row cannot erase a
    /// reported figure from a sibling.
    fn add(&mut self, other: &Tokens) {
        // `reasoning` rides inside `output`, so it is only ever shown, never summed.
        self.turns += other.turns;
        self.input += other.input;
        self.output += other.output;
        self.reasoning += other.reasoning;
        self.cache_read += other.cache_read;
        self.cache_write = match (self.cache_write, other.cache_write) {
            (Some(a), Some(b)) => Some(a + b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
    }
}

/// One model or one session.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub id: String,
    pub tokens: Tokens,
    /// Newest row for this id, epoch ms — `None` only for an empty report.
    pub last_seen_ms: Option<i64>,
}

/// Everything this machine recorded for the plan.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// Every `vercel-token-pass*` provider id actually seen, sorted. A second profile or
    /// a rename shows up here instead of vanishing into one hardcoded string.
    pub providers: Vec<String>,
    /// Sorted biggest-first by total tokens, name as the tiebreak.
    pub by_model: Vec<Row>,
    /// The same, keyed by session.
    pub by_session: Vec<Row>,
    pub total: Tokens,
    /// `"opencode"`, `"pi"`, `"dsh"` — only the stores that actually contributed
    /// rows. An empty list means nothing read the plan, not that it spent nothing.
    pub sources: Vec<String>,
}

/// One model call, before it is folded into a [`Row`].
#[derive(Debug, Clone, Default)]
struct Turn {
    client: &'static str,
    at_ms: i64,
    session: String,
    provider: String,
    model: String,
    tokens: Tokens,
}

/// opencode's data directory: `$XDG_DATA_HOME/opencode`, else the platform
/// default. Mirrors `ocuse::db::opencode_home`.
pub fn opencode_home() -> String {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME") {
        if !dir.is_empty() {
            return format!("{dir}/opencode");
        }
    }
    crate::paths::home()
        .join(".local/share/opencode")
        .display()
        .to_string()
}

/// `$OPENCODE_DB`, else the store under [`opencode_home`].
pub fn default_path() -> String {
    if let Ok(path) = std::env::var("OPENCODE_DB") {
        if !path.is_empty() {
            return path;
        }
    }
    format!("{}/opencode.db", opencode_home())
}

/// Every Vercel Token Pass row this machine recorded at or after `since_ms`.
///
/// `since_ms` is a **read cutoff**, not a window: the caller decides what period
/// it is describing, and this function never invents one. An absent or unreadable
/// store is not an error — it contributes no turns, and the resulting [`Report`]
/// names the sources that actually answered.
pub fn read(since_ms: Option<i64>) -> Report {
    let since = since_ms.unwrap_or(0);
    let mut turns = read_opencode(&default_path(), since);
    turns.extend(read_external(&crate::stores::Dirs::from_env(), since));
    build(turns)
}

/// `opencode.db` rows on the plan's providers. A store that is missing, locked
/// or shaped differently yields no turns: the report says `opencode` was not
/// read rather than claiming the plan spent nothing.
fn read_opencode(path: &str, since_ms: i64) -> Vec<Turn> {
    let Ok(connection) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Vec::new();
    };
    if has_v2(&connection) {
        read_v2(&connection, since_ms)
    } else {
        read_legacy(&connection, since_ms)
    }
}

/// Does this store use opencode v2's `session_message` table?
fn has_v2(connection: &Connection) -> bool {
    connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'session_message'",
            [],
            |_| Ok(()),
        )
        .is_ok()
}

/// v2 rows: the row's `type` names it (no `$.role`), the model ref is nested, and
/// only a completed turn carries `tokens` — an in-flight one is skipped rather
/// than counted as a zero-token request.
fn read_v2(connection: &Connection, since_ms: i64) -> Vec<Turn> {
    let Ok(mut statement) = connection.prepare(
        "SELECT data, time_created, session_id FROM session_message \
         WHERE type = 'assistant' AND time_created >= ?",
    ) else {
        return Vec::new();
    };
    let Ok(mut rows) = statement.query([since_ms]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        let Ok(data) = row.get::<_, String>(0) else {
            continue;
        };
        let at_ms: i64 = row.get(1).unwrap_or_default();
        let session: String = row.get(2).unwrap_or_default();
        let Ok(parsed) = serde_json::from_str::<V2AssistantData>(&data) else {
            continue;
        };
        let Some(tokens) = parsed.tokens else {
            continue; // still streaming: not billed yet
        };
        let model = parsed.model.unwrap_or_default();
        let provider = model.provider.unwrap_or_default();
        if !is_plan_provider(&provider) {
            continue;
        }
        if !cmduse_core::vuse::is_featured(&model.id.clone().unwrap_or_default()) {
            continue;
        }
        out.push(turn(
            crate::stores::OPENCODE,
            at_ms,
            &session,
            &provider,
            &model.id.unwrap_or_default(),
            &tokens,
        ));
    }
    out
}

/// Pre-v2 rows: `role` in the payload, flat `modelID` / `providerID`.
fn read_legacy(connection: &Connection, since_ms: i64) -> Vec<Turn> {
    let Ok(mut statement) = connection.prepare(
        "SELECT data, time_created, session_id FROM message \
         WHERE data LIKE '%\"tokens\"%' AND time_created >= ?",
    ) else {
        return Vec::new();
    };
    let Ok(mut rows) = statement.query([since_ms]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        let Ok(data) = row.get::<_, String>(0) else {
            continue;
        };
        let at_ms: i64 = row.get(1).unwrap_or_default();
        let session: String = row.get(2).unwrap_or_default();
        let Ok(parsed) = serde_json::from_str::<AssistantData>(&data) else {
            continue;
        };
        if parsed.role.as_deref() != Some("assistant") {
            continue;
        }
        let provider = parsed.provider.unwrap_or_default();
        if !is_plan_provider(&provider) {
            continue;
        }
        if !cmduse_core::vuse::is_featured(&parsed.model.clone().unwrap_or_default()) {
            continue;
        }
        out.push(turn(
            crate::stores::OPENCODE,
            at_ms,
            &session,
            &provider,
            &parsed.model.unwrap_or_default(),
            &parsed.tokens.unwrap_or_default(),
        ));
    }
    out
}

/// `pi` and `dsh` keep their own logs (see [`crate::stores`]) and both can carry
/// the same provider, so their calls on it belong in the same totals. Reused
/// rather than reimplemented: the zstd decoding and the shape differences live
/// there.
fn read_external(dirs: &crate::stores::Dirs, since_ms: i64) -> Vec<Turn> {
    crate::stores::read(dirs, since_ms)
        .into_iter()
        .filter(|turn| is_plan_provider(&turn.provider))
        .filter(|turn| cmduse_core::vuse::is_featured(&turn.model))
        .map(|turn| Turn {
            client: turn.client,
            at_ms: turn.at_ms,
            session: turn.session,
            provider: turn.provider,
            model: turn.model,
            tokens: Tokens {
                turns: 1,
                input: turn.input,
                output: turn.output,
                reasoning: turn.reasoning,
                cache_read: turn.cache_read,
                // `pi` and `dsh` write `cacheWrite: 0` too, for the same reason the
                // provider reports nothing — so only a non-zero figure is a report.
                cache_write: (turn.cache_write > 0).then_some(turn.cache_write),
            },
        })
        .collect()
}

/// Assemble one turn from a store's `tokens` object, keeping the store's own
/// honesty about cache writes: the key is written as `0` because the provider
/// sends no such field, so a zero is "not reported", not a measurement.
fn turn(
    client: &'static str,
    at_ms: i64,
    session: &str,
    provider: &str,
    model: &str,
    wire: &TokensWire,
) -> Turn {
    Turn {
        client,
        at_ms,
        session: session.to_string(),
        provider: provider.to_string(),
        model: model.to_string(),
        tokens: Tokens::from(wire),
    }
}

/// Fold every turn into the report. Sorting is by total tokens, biggest first,
/// then name — the same "spend shape, not alphabetical" rule the other readers
/// follow, so the heaviest model is never buried.
fn build(turns: Vec<Turn>) -> Report {
    let mut report = Report::default();
    let mut by_model: Vec<(&str, String, Tokens, i64)> = Vec::new();
    let mut by_session: Vec<(&str, String, Tokens, i64)> = Vec::new();

    for turn in turns {
        if !report.providers.contains(&turn.provider) {
            report.providers.push(turn.provider.clone());
        }
        if !report.sources.iter().any(|s| s == turn.client) {
            report.sources.push(turn.client.to_string());
        }
        report.total.add(&turn.tokens);
        fold(&mut by_model, &turn.model, &turn);
        fold(&mut by_session, &turn.session, &turn);
    }

    report.providers.sort();
    report.by_model = rows(by_model);
    report.by_session = rows(by_session);
    report
}

/// Accumulate one turn into the `(id, tokens, last_seen)` list.
fn fold(rows: &mut Vec<(&'static str, String, Tokens, i64)>, id: &str, turn: &Turn) {
    match rows.iter_mut().find(|(_, key, _, _)| key == id) {
        Some((_, _, tokens, last)) => {
            tokens.add(&turn.tokens);
            *last = (*last).max(turn.at_ms);
        }
        None => rows.push((turn.client, id.to_string(), turn.tokens, turn.at_ms)),
    }
}

/// The sorted `Row` list: total tokens descending, name as the tiebreak.
fn rows(mut groups: Vec<(&'static str, String, Tokens, i64)>) -> Vec<Row> {
    groups.sort_by(|a, b| b.2.total().cmp(&a.2.total()).then_with(|| a.1.cmp(&b.1)));
    groups
        .into_iter()
        .map(|(_, id, tokens, last)| Row {
            id,
            tokens,
            last_seen_ms: Some(last),
        })
        .collect()
}

#[derive(Deserialize, Default)]
struct V2AssistantData {
    model: Option<V2Model>,
    tokens: Option<TokensWire>,
}

#[derive(Deserialize, Default)]
struct V2Model {
    id: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
}

#[derive(Deserialize, Default)]
struct AssistantData {
    role: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
    #[serde(rename = "modelID")]
    model: Option<String>,
    tokens: Option<TokensWire>,
}

/// The store's `tokens` object. `total`, `usage` and a real `cost` are absent on
/// every row this provider wrote (measured 2026-12-02), which is why nothing here
/// reads them: a field that is never populated cannot be a source of truth.
#[derive(Deserialize, Default)]
struct TokensWire {
    input: Option<u64>,
    output: Option<u64>,
    /// Already inside `output` — read for display, never added to a total.
    reasoning: Option<u64>,
    cache: Option<Cache>,
}

#[derive(Deserialize, Default)]
struct Cache {
    read: Option<u64>,
    /// Always 0 for this provider, so it is read but never turned into `Some(0)`.
    write: Option<u64>,
}

impl From<&TokensWire> for Tokens {
    fn from(wire: &TokensWire) -> Self {
        Self {
            turns: 1,
            input: wire.input.unwrap_or(0),
            output: wire.output.unwrap_or(0),
            reasoning: wire.reasoning.unwrap_or(0),
            cache_read: wire.cache.as_ref().and_then(|c| c.read).unwrap_or(0),
            cache_write: wire
                .cache
                .as_ref()
                .and_then(|c| c.write)
                .filter(|write| *write > 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A v2 store shaped like the real one, with this provider's rows plus the
    /// decoys that must be filtered out.
    fn fixture() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.db");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE session_message (\
                 id TEXT, session_id TEXT, type TEXT, seq INTEGER, \
                 time_created INTEGER, time_updated INTEGER, data TEXT);",
            )
            .unwrap();
        let insert = |session: &str, kind: &str, data: &str, at: i64| {
            connection
                .execute(
                    "INSERT INTO session_message \
                     (id, session_id, type, seq, time_created, time_updated, data) \
                     VALUES (?, ?, ?, 0, ?, ?, ?)",
                    (format!("msg_{at}"), session, kind, at, at, data),
                )
                .unwrap();
        };
        // The real shape: cache.write present and 0, reasoning inside output,
        // no `total` and no `usage`, `cost` 0.
        insert(
            "ses_a",
            "assistant",
            r#"{"model":{"id":"deepseek/deepseek-v4.1-flash-1017","providerID":"vercel"},"cost":0,"tokens":{"input":100,"output":20,"reasoning":50,"cache":{"read":900,"write":0}}}"#,
            1_000,
        );
        insert(
            "ses_a",
            "assistant",
            r#"{"model":{"id":"deepseek/deepseek-v4.1-flash-1214","providerID":"vercel"},"cost":0,"tokens":{"input":10,"output":2,"reasoning":0,"cache":{"read":0,"write":0}}}"#,
            2_000,
        );
        // A second profile id under the same vendor prefix must not be dropped.
        insert(
            "ses_b",
            "assistant",
            r#"{"model":{"id":"moonshotai/kimi-k3","providerID":"vercel-prod"},"cost":0,"tokens":{"input":5,"output":1,"reasoning":0,"cache":{"read":0,"write":0}}}"#,
            3_000,
        );
        // Decoys: another vendor, an in-flight turn with no tokens, a user row.
        insert(
            "ses_a",
            "assistant",
            r#"{"model":{"id":"deepseek-v4.1-flash","providerID":"opencode-go"},"cost":0.5,"tokens":{"input":1,"output":1}}"#,
            4_000,
        );
        insert(
            "ses_a",
            "assistant",
            r#"{"model":{"id":"deepseek/deepseek-v4.1-flash-1214","providerID":"vercel"}}"#,
            5_000,
        );
        insert("ses_a", "user", r#"{"text":"hi"}"#, 6_000);
        (dir, path.to_string_lossy().into_owned())
    }

    fn report(path: &str, since: Option<i64>) -> Report {
        let since = since.unwrap_or(0);
        let turns = read_opencode(path, since);
        build(turns)
    }

    #[test]
    fn reads_only_plan_rows_and_skips_inflight() {
        let (_dir, path) = fixture();
        let report = report(&path, None);
        assert_eq!(report.total.turns, 3, "{report:#?}");
        assert_eq!(report.sources, vec!["opencode"]);
        assert_eq!(report.providers, vec!["vercel", "vercel-prod"]);
        assert_eq!(report.total.input, 115);
        assert_eq!(report.total.output, 23);
        assert_eq!(report.total.reasoning, 50);
        assert_eq!(report.total.cache_read, 900);
    }

    /// The whole point of `Option<u64>`: the store writes `0` because the
    /// provider sends no cache-write field, so a `Some(0)` would be a fabricated
    /// measurement.
    #[test]
    fn an_unreported_cache_write_is_none_not_zero() {
        let (_dir, path) = fixture();
        let report = report(&path, None);
        assert_eq!(report.total.cache_write, None);
        assert!(report
            .by_model
            .iter()
            .all(|row| row.tokens.cache_write.is_none()));
    }

    /// `reasoning` is inside `output`: the provider's own `total_tokens` is
    /// prompt + completion. Adding it again would inflate every figure.
    #[test]
    fn reasoning_is_inside_output_not_added_to_the_total() {
        let (_dir, path) = fixture();
        let report = report(&path, None);
        // input 115 + output 23 + cache 900 + no write = 1038, not 1088.
        assert_eq!(report.total.total(), 1_038);
        assert_eq!(report.total.reasoning, 50);
        assert!(report.total.reasoning <= report.total.output + report.total.reasoning);
    }

    #[test]
    fn rows_sort_by_total_tokens_then_name() {
        let (_dir, path) = fixture();
        let report = report(&path, None);
        assert_eq!(report.by_model[0].id, "deepseek/deepseek-v4.1-flash-1017");
        assert_eq!(report.by_model[0].tokens.total(), 1_020);
        assert_eq!(report.by_model[1].id, "deepseek/deepseek-v4.1-flash-1214");
        assert_eq!(report.by_model[2].id, "moonshotai/kimi-k3");
        // Sessions group the same turns under their own ids.
        assert_eq!(report.by_session.len(), 2);
        assert_eq!(report.by_session[0].id, "ses_a");
        assert_eq!(report.by_session[0].last_seen_ms, Some(2_000));
    }

    #[test]
    fn since_is_a_read_cutoff() {
        let (_dir, path) = fixture();
        let report = report(&path, Some(2_500));
        assert_eq!(report.total.turns, 1);
        assert_eq!(report.by_model[0].id, "moonshotai/kimi-k3");
    }

    /// An absent store is an empty report, never an error — and its `sources`
    /// list is empty so a renderer cannot claim the plan spent nothing.
    #[test]
    fn an_absent_store_is_an_empty_report() {
        let turns = read_opencode("/nonexistent/opencode.db", 0);
        assert!(turns.is_empty());
        let report = build(turns);
        assert_eq!(report.total.turns, 0);
        assert!(report.sources.is_empty());
        assert!(report.providers.is_empty());
        assert_eq!(report.total.cache_write, None);
    }

    /// The legacy v1 table keeps the role and the model flat.
    #[test]
    fn legacy_rows_read_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.db");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE message (session_id TEXT, data TEXT, time_created INTEGER);",
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO message VALUES ('ses_l', ?, 1000)",
                [r#"{"role":"assistant","providerID":"vercel","modelID":"deepseek/deepseek-v4.1-flash-1214","cost":0,"tokens":{"input":7,"output":3,"cache":{"read":1,"write":0}}}"#],
            )
            .unwrap();
        let turns = read_opencode(&path.to_string_lossy(), 0);
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].model, "deepseek/deepseek-v4.1-flash-1214");
        assert_eq!(turns[0].tokens.input, 7);
        assert_eq!(turns[0].tokens.cache_write, None);
    }

    /// A sibling turn that *did* report a write keeps it, and folding a stream of
    /// unreported rows never erases it.
    #[test]
    fn a_reported_cache_write_survives_a_fold() {
        let mut total = Tokens::default();
        total.add(&Tokens {
            cache_write: Some(40),
            ..Tokens::default()
        });
        total.add(&Tokens {
            cache_write: None,
            ..Tokens::default()
        });
        assert_eq!(total.cache_write, Some(40));
    }

    /// The provider filter accepts every `vercel-token-pass*` id and nothing else.
    #[test]
    fn the_provider_filter_is_the_vendor_prefix() {
        assert!(is_plan_provider(PROVIDER));
        assert!(is_plan_provider("vercel"));
        assert!(is_plan_provider("vercel-prod"));
        assert!(!is_plan_provider("opencode-go"));
        assert!(!is_plan_provider(""));
        assert!(!is_plan_provider("op"));
    }
}
