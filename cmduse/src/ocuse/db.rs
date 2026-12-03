// opencode's own message store, read-only.
//
// Every assistant row opencode writes carries a provider, model, `cost` and
// `tokens`, plus a timestamp — a complete, backfilled per-request record for
// everything the agent ran on this machine. Unlike CommandCode (subscription,
// cost 0), opencode-go rows carry real cost, so this is also the spend figure.
//
// Two layouts: v1 `message` keeps them flat (`role` / `modelID` / `providerID`),
// v2 `session_message` puts the role in the row's `type` and nests the model
// (`model.id` / `model.providerID`). v2 stopped appending to `message` at the
// migration, so reading only the legacy table reports zero for every recent
// session; `read_rows` picks by table and keeps `message` as the fallback.
//
// Read-only by construction: `OpenFlags::SQLITE_OPEN_READ_ONLY`, so a running
// opencode is unaffected.
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;

#[derive(Debug, Clone, Default)]
pub struct Row {
    /// Which local client ran the call — `opencode`, `dsh` or `pi`. The report
    /// names every client it counted, since only opencode's own store was visible
    /// before and a total that silently grew would look like a drift.
    pub client: &'static str,
    pub at_ms: i64,
    pub session: String,
    pub provider: String,
    pub model: String,
    pub cost_usd: f64,
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

#[derive(Deserialize)]
struct AssistantData {
    role: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
    #[serde(rename = "modelID")]
    model: Option<String>,
    cost: Option<f64>,
    tokens: Option<Tokens>,
}

/// v2 keeps the role in `session_message.type` (the row selector, so it is not
/// in the payload) and nests the model ref: `model.id` / `model.providerID`.
#[derive(Deserialize, Default)]
struct V2AssistantData {
    model: Option<V2Model>,
    cost: Option<f64>,
    tokens: Option<Tokens>,
}

#[derive(Deserialize, Default)]
struct V2Model {
    id: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
}

#[derive(Deserialize)]
struct Tokens {
    input: Option<u64>,
    output: Option<u64>,
    /// Billed at the output rate by opencode itself, so pricing must count it.
    reasoning: Option<u64>,
    cache: Option<Cache>,
}

#[derive(Deserialize)]
struct Cache {
    read: Option<u64>,
    write: Option<u64>,
}

/// Providers that belong to this tool. `opencode-go` is the Go subscription,
/// `opencode` the Zen pay-as-you-go gateway.
pub const PROVIDERS: [&str; 2] = ["opencode-go", "opencode"];

/// The `LIKE` hint that narrows the store read to this family's rows before
/// their JSON is parsed.
///
/// Both ids share the `opencode` stem and opencode writes the model ref compactly
/// (`"providerID":"opencode-go"`), so one prefix covers both. Without it the walk
/// deserializes every foreign assistant row in the window — 2.1 GB here against
/// 1.27 GB for this family — which was the whole 30-second one-shot. It
/// **narrows, never decides**: `keep` still runs on every parsed row, so a row
/// the pattern misses is skipped and a foreign row it happens to match is
/// rejected after parsing.
pub const PAYLOAD_HINT: &str = "%\"providerID\":\"opencode%";

/// opencode's own directory: `$XDG_DATA_HOME/opencode`, else
/// `~/.local/share/opencode`. Holds the store — which carries the Go credential
/// in v2's `credential` table — and `auth.json`, the legacy v1 file.
pub fn opencode_home() -> String {
    let base = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{home}/.local/share")
    });
    format!("{base}/opencode")
}

/// Default store location: `$OPENCODE_DB`, else the XDG data dir.
pub fn default_path() -> String {
    if let Ok(path) = std::env::var("OPENCODE_DB") {
        return path;
    }
    format!("{}/opencode.db", opencode_home())
}

/// The Go credential opencode itself is using.
///
/// v2 keeps provider credentials in the store's `credential` table; `auth.json`
/// is the legacy v1 file. Reading the file alone produced a dashboard that said
/// `api_key_expired` while Go inference worked: `/connect` had written the
/// replacement key to the store, and the file still held the superseded one.
/// `opencode-go` is the Go subscription and `opencode` is Zen — the same
/// account, and the endpoint answers an entitlement refusal for a Zen key
/// rather than silence, which is more useful than no key at all.
pub fn credential_key() -> Option<String> {
    credential_keys(&PROVIDERS).into_iter().next()
}

/// Every stored key for `providers`, best first: an active row beats an
/// inactive one, then the order the caller listed the providers in, then the
/// newest row. A re-connected account leaves the superseded row behind as
/// inactive, so "first" is the credential opencode itself would use.
pub fn credential_keys(providers: &[&str]) -> Vec<String> {
    credential_keys_at(&default_path(), providers)
}

pub fn credential_keys_at(path: &str, providers: &[&str]) -> Vec<String> {
    if providers.is_empty() {
        return Vec::new();
    }
    let Ok(connection) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Vec::new();
    };
    let list = vec!["?"; providers.len()].join(", ");
    let sql = format!(
        "SELECT value, integration_id, active, time_updated FROM credential \
         WHERE integration_id IN ({list})"
    );
    let Ok(mut statement) = connection.prepare(&sql) else {
        return Vec::new();
    };
    let params: Vec<&dyn rusqlite::ToSql> = providers
        .iter()
        .map(|p| p as &dyn rusqlite::ToSql)
        .collect();
    let Ok(rows) = statement.query_map(params.as_slice(), |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<i64>>(2)?.unwrap_or(0),
            row.get::<_, i64>(3)?,
        ))
    }) else {
        return Vec::new();
    };
    let mut ranked: Vec<(i64, usize, i64, String)> = rows
        .flatten()
        .filter_map(|(value, provider, active, updated)| {
            let credential: Credential = serde_json::from_str(&value).ok()?;
            let provider = provider?;
            let rank = providers.iter().position(|p| *p == provider)?;
            Some((active, rank, updated, credential.key?))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
    let mut keys: Vec<String> = Vec::new();
    for (_, _, _, key) in ranked {
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// `credential.value` is the connector's own JSON — `{"type":"key","key":"…"}`
/// for a pasted API key. Only the key is read; the rest is its business.
#[derive(Deserialize)]
struct Credential {
    key: Option<String>,
}

/// What a store read found: the rows, and the clients the reader actually
/// **opened**.
///
/// `clients` is what was consulted, not what happened to have a row in the
/// window. `opencode.db` is always opened (a failure there is the caller's
/// exit), and `pi`/`dsh` are opened when their session root exists. A window
/// that narrows to an empty result still names them, because "no store" and
/// "no turns this period" are different answers and this field is how a
/// consumer tells them apart — the rule the repo states for `--json`'s
/// `clients` ("every source read").
#[derive(Debug, Default)]
pub struct Read {
    pub rows: Vec<Row>,
    /// `opencode`, plus `pi`/`dsh` when their store exists — in read order.
    pub clients: Vec<&'static str>,
}

/// Every OpenCode-owned assistant row at or after `since_ms` — rows only, for a
/// caller that does not need the client list.
///
/// Reads v2's `session_message` when the store has it, and the legacy `message`
/// table otherwise, so an upgraded opencode does not read as "no usage" — v2
/// stopped appending to `message` at the migration, and every report was zero
/// until this branch existed. `time_created >= ?` keeps either scan bounded, and
/// [`PAYLOAD_HINT`] narrows it to this family before the JSON is parsed; rows are
/// still filtered by provider in Rust because the payload is not indexed.
pub fn read_rows(path: &str, since_ms: i64) -> Result<Vec<Row>, String> {
    read_opencode(path, since_ms)
}

/// opencode.db alone: the hinted read this family's rows come from.
///
/// Serde, not a SQL projection, and that is a measurement rather than a default:
/// this family is 1.27 GB of real rows, so a projection was tried and measured
/// **slower** on the release binary (8 `json_extract` calls 2.13 s, 3 blob
/// extracts 1.80 s, against serde's 1.53 s) — SQLite re-parses the payload once
/// per `json_extract`, so eight calls cost more than one serde walk. The
/// payload is not the remaining cost either: with the period-derived cutoff the
/// whole store read is ~0.5 s, and the rest of a one-shot is the account call.
pub(crate) fn read_opencode(path: &str, since_ms: i64) -> Result<Vec<Row>, String> {
    read_with_payload(path, since_ms, Some(PAYLOAD_HINT), |provider| {
        PROVIDERS.contains(&provider)
    })
}

/// The same read with the provider filter supplied by the caller.
///
/// One store, several dashboards: `oduse` meters a different provider on the same
/// `opencode.db` (its own `open-design` family), so it passes its own predicate
/// instead of growing a second reader that would drift from this one.
pub fn read_with(
    path: &str,
    since_ms: i64,
    keep: impl Fn(&str) -> bool,
) -> Result<Vec<Row>, String> {
    read_with_payload(path, since_ms, None, keep)
}

/// The same read with an optional payload prefilter pushed into SQL.
///
/// `payload` is a `LIKE` pattern matched against the row's JSON, so a dashboard
/// that meters one provider family does not deserialize every foreign turn it
/// holds. On this machine `session_message` carries ~2.7 GB of assistant JSON in
/// a 120-day window while one provider family is ~70 MB of it, and the walk was
/// the whole cost of the run: 33 s wall, 100% of the samples inside the serde
/// visitor. The pattern is only ever a **narrowing** hint — `keep` still decides,
/// after parsing, whether a row counts — so an over-broad pattern can cost a
/// little extra parse but can never add a wrong row.
///
/// The pattern must be a literal `LIKE` body (callers pass a `&'static str`); it
/// is spliced into the statement, never bound as a parameter, because a `LIKE`
/// value would be a `?` and leave the planner no cheaper. Rows whose payload does
/// not contain it are skipped before the JSON is touched.
pub fn read_with_payload(
    path: &str,
    since_ms: i64,
    payload: Option<&str>,
    keep: impl Fn(&str) -> bool,
) -> Result<Vec<Row>, String> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("open {path}: {e}"))?;
    if has_v2(&connection) {
        read_v2(&connection, since_ms, payload, &keep)
    } else {
        read_legacy(&connection, since_ms, payload, &keep)
    }
}

/// opencode's store plus the other local clients spending the same allowance.
///
/// `pi` and `dsh` keep their own session logs (see [`crate::stores`]), and both
/// run on `opencode-go`, so their calls are the same plan's usage. Only rows on
/// [`PROVIDERS`] are added: a client pointed at some other gateway is not this
/// dashboard's traffic.
///
/// Returns the rows **and** the clients opened, because naming only the clients
/// that produced a row in the current window reports an empty list when the
/// reader did open every store — a consumer then cannot tell "nothing was
/// consulted" from "nothing this period".
pub fn read_all(path: &str, since_ms: i64) -> Result<Read, String> {
    let mut rows = read_opencode(path, since_ms)?;
    let dirs = crate::stores::Dirs::from_env();
    // Named whether or not they held a row this window: the store was opened.
    let mut clients = vec![crate::stores::OPENCODE];
    for (label, root) in [
        (crate::stores::PI, &dirs.pi),
        (crate::stores::DSH, &dirs.dsh),
    ] {
        if root.is_dir() {
            clients.push(label);
        }
    }
    rows.extend(external(&dirs, since_ms));
    Ok(Read { rows, clients })
}

/// Map the extra clients' turns onto this module's rows, dropping any model call
/// that did not run on a Go/Zen provider.
fn external(dirs: &crate::stores::Dirs, since_ms: i64) -> Vec<Row> {
    let catalog = crate::ocuse::zen::catalog();
    crate::stores::read(dirs, since_ms)
        .into_iter()
        .filter(|turn| PROVIDERS.contains(&turn.provider.as_str()))
        .map(|turn| {
            // dsh records no cost of its own, and the daily/hourly/session/model
            // reports sum `cost_usd` rather than pricing — so price it here on the
            // documented schedule, the same fallback `window::build` applies.
            let priced = catalog
                .price(
                    &turn.model,
                    turn.at_ms,
                    turn.input,
                    turn.output,
                    turn.reasoning,
                    turn.cache_read,
                    turn.cache_write,
                )
                .unwrap_or(turn.cost_usd);
            Row {
                client: turn.client,
                at_ms: turn.at_ms,
                session: turn.session,
                provider: turn.provider,
                model: turn.model,
                cost_usd: priced,
                input: turn.input,
                output: turn.output,
                reasoning: turn.reasoning,
                cache_read: turn.cache_read,
                cache_write: turn.cache_write,
            }
        })
        .collect()
}

/// A `LIKE` clause for the optional payload hint, or an empty string when
/// there is none.
///
/// The pattern is spliced into the statement rather than bound, so it must be a
/// literal the caller controls (`&'static str` at every call site). A quote or a
/// semicolon would end the statement, so those are refused outright instead of
/// being escaped — the whole point of the type here is that no value from outside
/// this crate can ever reach it.
///
/// `pub(crate)` because `arkuse` reads the same store with its own table
/// functions and would otherwise carry a second copy of this validation.
pub(crate) fn payload_filter(payload: Option<&str>) -> Result<String, String> {
    let Some(pattern) = payload else {
        return Ok(String::new());
    };
    if pattern.chars().any(|c| c == '\'' || c == ';' || c == '\0') {
        return Err(format!("payload filter is not a literal: {pattern}"));
    }
    Ok(format!(" AND data LIKE '{pattern}'"))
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

/// v2 rows: the row's `type` names it (no `$.role`), the model ref is nested,
/// and only a completed turn carries `tokens` — an in-flight one is skipped
/// rather than counted as a zero-token request.
fn read_v2(
    connection: &Connection,
    since_ms: i64,
    payload: Option<&str>,
    keep: &impl Fn(&str) -> bool,
) -> Result<Vec<Row>, String> {
    // The payload hint is spliced, so it is validated as a literal safety
    // measure: no quote, no comment, no wildcard escaping of the statement.
    let filter = payload_filter(payload)?;
    let sql = format!(
        "SELECT data, time_created, session_id FROM session_message
         WHERE type = 'assistant' AND time_created >= ?{filter}"
    );
    let mut statement = connection
        .prepare(&sql)
        .map_err(|e| format!("prepare: {e}"))?;
    let mut rows = statement
        .query([since_ms])
        .map_err(|e| format!("query: {e}"))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("row: {e}"))? {
        let data: String = row.get(0).map_err(|e| format!("data: {e}"))?;
        let at_ms: i64 = row.get(1).map_err(|e| format!("time: {e}"))?;
        let session: String = row.get(2).unwrap_or_default();
        let Ok(parsed) = serde_json::from_str::<V2AssistantData>(&data) else {
            continue;
        };
        let Some(tokens) = parsed.tokens else {
            continue; // still streaming: not billed yet
        };
        let model = parsed.model.unwrap_or_default();
        let provider = model.provider.unwrap_or_default();
        if !keep(&provider) {
            continue;
        }
        out.push(Row {
            client: crate::stores::OPENCODE,
            at_ms,
            session,
            provider,
            model: model.id.unwrap_or_default(),
            cost_usd: parsed.cost.unwrap_or(0.0),
            input: tokens.input.unwrap_or(0),
            output: tokens.output.unwrap_or(0),
            reasoning: tokens.reasoning.unwrap_or(0),
            cache_read: tokens.cache.as_ref().and_then(|c| c.read).unwrap_or(0),
            cache_write: tokens.cache.and_then(|c| c.write).unwrap_or(0),
        });
    }
    Ok(out)
}

/// Pre-v2 rows: `role` in the payload, flat `modelID` / `providerID`.
fn read_legacy(
    connection: &Connection,
    since_ms: i64,
    payload: Option<&str>,
    keep: &impl Fn(&str) -> bool,
) -> Result<Vec<Row>, String> {
    let filter = payload_filter(payload)?;
    let sql = format!(
        "SELECT data, time_created, session_id FROM message
         WHERE data LIKE '%\"tokens\"%' AND time_created >= ?{filter}"
    );
    let mut statement = connection
        .prepare(&sql)
        .map_err(|e| format!("prepare: {e}"))?;
    let mut rows = statement
        .query([since_ms])
        .map_err(|e| format!("query: {e}"))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("row: {e}"))? {
        let data: String = row.get(0).map_err(|e| format!("data: {e}"))?;
        let at_ms: i64 = row.get(1).map_err(|e| format!("time: {e}"))?;
        let session: String = row.get(2).unwrap_or_default();
        let Ok(parsed) = serde_json::from_str::<AssistantData>(&data) else {
            continue;
        };
        if parsed.role.as_deref() != Some("assistant") {
            continue;
        }
        let provider = parsed.provider.unwrap_or_default();
        if !keep(&provider) {
            continue;
        }
        let tokens = parsed.tokens.unwrap_or(Tokens {
            input: None,
            output: None,
            reasoning: None,
            cache: None,
        });
        out.push(Row {
            client: crate::stores::OPENCODE,
            at_ms,
            session,
            provider,
            model: parsed.model.unwrap_or_default(),
            cost_usd: parsed.cost.unwrap_or(0.0),
            input: tokens.input.unwrap_or(0),
            output: tokens.output.unwrap_or(0),
            reasoning: tokens.reasoning.unwrap_or(0),
            cache_read: tokens.cache.as_ref().and_then(|c| c.read).unwrap_or(0),
            cache_write: tokens.cache.and_then(|c| c.write).unwrap_or(0),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A miniature store, shaped like the real one.
    fn fixture() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.db");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE message (session_id TEXT, data TEXT, time_created INTEGER);",
            )
            .unwrap();
        let insert = |data: &str, at: i64| {
            connection
                .execute(
                    "INSERT INTO message VALUES ('ses_fixture', ?, ?)",
                    (data, at),
                )
                .unwrap();
        };
        insert(
            r#"{"role":"assistant","providerID":"opencode-go","modelID":"glm-5.3-flash","cost":0.5,"tokens":{"input":10,"output":2,"cache":{"read":7,"write":0}}}"#,
            1_000,
        );
        insert(
            r#"{"role":"assistant","providerID":"opencode","modelID":"gpt-5.5","cost":1.25,"tokens":{"input":1,"output":1}}"#,
            2_000,
        );
        insert(
            r#"{"role":"user","providerID":"opencode-go","tokens":{"input":1}}"#,
            3_000,
        );
        insert(
            r#"{"role":"assistant","providerID":"command-code-openai","modelID":"deepseek-v4.1-flash","cost":9.0,"tokens":{"input":1}}"#,
            4_000,
        );
        (dir, path.to_string_lossy().into_owned())
    }

    #[test]
    fn reads_only_opencode_assistant_rows_in_window() {
        let (_dir, path) = fixture();
        let rows = read_rows(&path, 0).unwrap();
        assert_eq!(rows.len(), 2, "{rows:#?}");
        assert_eq!(rows[0].provider, "opencode-go");
        assert_eq!(rows[0].cache_read, 7);
        assert!((rows[0].cost_usd - 0.5).abs() < f64::EPSILON);
        assert_eq!(rows[1].model, "gpt-5.5");
        assert_eq!(rows[0].client, crate::stores::OPENCODE);

        let later = read_rows(&path, 1_500).unwrap();
        assert_eq!(later.len(), 1);
        assert_eq!(later[0].provider, "opencode");
    }

    /// The extra clients are the same allowance only where the provider says so:
    /// a `pi` session pointed at another gateway is not Go usage.
    #[test]
    fn other_clients_keep_only_go_and_zen_rows() {
        let dir = tempfile::tempdir().unwrap();
        let pi = dir.path().join("pi/--p--");
        std::fs::create_dir_all(&pi).unwrap();
        std::fs::write(
            pi.join("s.jsonl"),
            concat!(
                r#"{"type":"message","message":{"role":"assistant","provider":"opencode-go","model":"glm-5.2","timestamp":1000,"usage":{"input":10,"output":1}}}"#,
                "\n",
                r#"{"type":"message","message":{"role":"assistant","provider":"openrouter","model":"glm-5.2","timestamp":1000,"usage":{"input":10,"output":1}}}"#,
                "\n",
            ),
        )
        .unwrap();
        let dirs = crate::stores::Dirs {
            dsh: dir.path().join("dsh"),
            pi: dir.path().join("pi"),
        };
        let rows = external(&dirs, 0);
        assert_eq!(rows.len(), 1, "{rows:#?}");
        assert_eq!(rows[0].client, crate::stores::PI);
        assert_eq!(rows[0].provider, "opencode-go");
        assert_eq!(rows[0].input, 10);
    }

    /// v2 holds the live credential; the legacy file is only where a v1 install
    /// kept one — and reading that alone is what reported `api_key_expired` while
    /// Go inference worked.
    #[test]
    fn the_live_credential_comes_from_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.db");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE credential (\
                 id TEXT PRIMARY KEY, integration_id TEXT, label TEXT NOT NULL, \
                 value TEXT NOT NULL, connector_id TEXT, method_id TEXT, active INTEGER, \
                 time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);",
            )
            .unwrap();
        let insert = |integration: &str, key: &str, active: i64, at: i64| {
            connection
                .execute(
                    "INSERT INTO credential (id, integration_id, label, value, active, \
                     time_created, time_updated) VALUES (?, ?, 'x', ?, ?, ?, ?)",
                    (
                        format!("cred_{at}"),
                        integration,
                        format!(r#"{{"type":"key","key":"{key}"}}"#),
                        active,
                        at,
                        at,
                    ),
                )
                .unwrap();
        };
        insert("opencode", "zen", 1, 9_000);
        insert("opencode-go", "go-old", 0, 1_000);
        insert("opencode-go", "go-new", 1, 2_000);
        let path = path.to_string_lossy().into_owned();
        // An active Go row beats Zen and the inactive row it replaced, whatever
        // the timestamps say (Zen's is the newest here).
        assert_eq!(
            credential_keys_at(&path, &PROVIDERS)
                .first()
                .map(String::as_str),
            Some("go-new")
        );

        // An empty key is not a key: nothing to send.
        connection
            .execute(
                "INSERT INTO credential (id, integration_id, label, value, active, \
                 time_created, time_updated) VALUES ('cred_empty', 'opencode-go', 'x', \
                 '{\"type\":\"key\",\"key\":\"\"}', 1, 3_000, 3_000)",
                [],
            )
            .unwrap();
        assert!(!credential_keys_at(&path, &PROVIDERS)
            .iter()
            .any(String::is_empty));

        // A store with no such table (v1) reads as "ask the legacy file".
        let legacy = dir.path().join("legacy.db");
        Connection::open(&legacy).unwrap();
        assert!(credential_keys_at(&legacy.to_string_lossy(), &PROVIDERS).is_empty());
    }

    /// A v2 store: `session_message`, role in `type`, model ref nested.
    fn v2_fixture() -> (tempfile::TempDir, String) {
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
        let insert = |kind: &str, data: &str, at: i64| {
            connection
                .execute(
                    "INSERT INTO session_message \
                     (id, session_id, type, seq, time_created, time_updated, data) \
                     VALUES (?, 'ses_v2', ?, 0, ?, ?, ?)",
                    (format!("msg_{at}"), kind, at, at, data),
                )
                .unwrap();
        };
        insert(
            "assistant",
            r#"{"model":{"id":"glm-5.3-flash","providerID":"opencode-go"},"cost":0.5,"tokens":{"input":10,"output":2,"cache":{"read":7,"write":0}}}"#,
            1_000,
        );
        insert(
            "assistant",
            r#"{"model":{"id":"gpt-5.5","providerID":"opencode"},"cost":1.25,"tokens":{"input":1,"output":1}}"#,
            2_000,
        );
        // In-flight: a model ref but no tokens yet.
        insert(
            "assistant",
            r#"{"model":{"id":"gpt-5.5","providerID":"opencode"}}"#,
            3_000,
        );
        // The role lives in `type`, so this user row must not count.
        insert("user", r#"{"text":"hi"}"#, 4_000);
        insert(
            "assistant",
            r#"{"model":{"id":"deepseek","providerID":"command-code-openai"},"cost":9.0,"tokens":{"input":1}}"#,
            5_000,
        );
        (dir, path.to_string_lossy().into_owned())
    }

    #[test]
    fn reads_v2_rows_skipping_inflight_and_foreign_providers() {
        let (_dir, path) = v2_fixture();
        let rows = read_rows(&path, 0).unwrap();
        assert_eq!(rows.len(), 2, "{rows:#?}");
        assert_eq!(rows[0].provider, "opencode-go");
        assert_eq!(rows[0].model, "glm-5.3-flash");
        assert_eq!(rows[0].cache_read, 7);
        assert!((rows[0].cost_usd - 0.5).abs() < f64::EPSILON);
        assert_eq!(rows[1].model, "gpt-5.5");

        let later = read_rows(&path, 1_500).unwrap();
        assert_eq!(later.len(), 1);
        assert_eq!(later[0].provider, "opencode");
    }

    #[test]
    fn missing_database_is_an_error_not_a_panic() {
        let error = read_rows("/nonexistent/opencode.db", 0).unwrap_err();
        assert!(error.contains("open"), "{error}");
    }

    /// The payload hint must never drop a provider: the hinted read and an
    /// unhinted one see the same provider set, because the hint only narrows the
    /// SQL and the predicate still decides. Both Go and Zen rows are in the
    /// fixture for exactly this reason.
    #[test]
    fn the_payload_hint_never_drops_a_provider() {
        let (_dir, path) = v2_fixture();
        let hinted = read_rows(&path, 0).unwrap();
        let unhinted = read_with(&path, 0, |provider| PROVIDERS.contains(&provider)).unwrap();
        let set = |rows: &[Row]| {
            let mut ids: Vec<String> = rows.iter().map(|row| row.provider.clone()).collect();
            ids.sort();
            ids.dedup();
            ids
        };
        assert_eq!(set(&hinted), set(&unhinted), "hinted {hinted:#?}");
        assert_eq!(
            set(&hinted),
            vec!["opencode".to_string(), "opencode-go".to_string()]
        );
        assert_eq!(hinted.len(), unhinted.len());
        for (a, b) in hinted.iter().zip(&unhinted) {
            assert_eq!(
                (&a.provider, &a.model, a.cost_usd),
                (&b.provider, &b.model, b.cost_usd)
            );
        }
    }

    /// The hint narrows without deciding in the other direction too: a row whose
    /// payload does not carry the substring is not invented by it.
    #[test]
    fn the_payload_hint_is_not_the_predicate() {
        assert!(!payload_filter(Some("%\"providerID\":\"opencode%"))
            .unwrap()
            .is_empty());
        assert_eq!(payload_filter(None).unwrap(), "");
        // A value from outside this crate can never reach the statement.
        assert!(payload_filter(Some("%' OR 1=1 --%")).is_err());
        assert!(payload_filter(Some("x;y")).is_err());
    }
}
