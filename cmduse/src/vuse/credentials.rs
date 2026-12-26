use rusqlite::{Connection, OpenFlags};
use std::env;

pub fn resolve() -> Result<String, String> {
    if let Ok(v) = env::var("VERCEL_TOKEN_PASS_API_KEY") {
        let v = v.trim();
        if !v.is_empty() {
            return Ok(v.to_string());
        }
    }
    let path = if let Ok(p) = env::var("OPENCODE_DB") {
        if !p.trim().is_empty() {
            p
        } else {
            default_db_path()
        }
    } else {
        default_db_path()
    };
    let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("open {path}: {e}"))?;
    let mut stmt = conn.prepare(
        "SELECT value FROM credential WHERE integration_id = 'vercel' AND active = 1 AND lower(label) LIKE '%token pass%' ORDER BY time_updated DESC LIMIT 1"
    ).map_err(|e| e.to_string())?;
    let value: String = stmt.query_row([], |r| r.get(0)).map_err(|_| {
        "no Token Pass credential found; refusing to use an AI Gateway key".to_string()
    })?;
    let parsed: serde_json::Value = serde_json::from_str(&value).map_err(|e| e.to_string())?;
    let key = parsed
        .get("key")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "no key field".to_string())?;
    Ok(key.to_string())
}

fn default_db_path() -> String {
    if let Ok(dir) = env::var("XDG_DATA_HOME") {
        if !dir.is_empty() {
            return format!("{dir}/opencode/opencode.db");
        }
    }
    let home = env::var("HOME").unwrap_or_default();
    format!("{home}/.local/share/opencode/opencode.db")
}

pub fn is_gateway_env_ignored() -> bool {
    true
}
