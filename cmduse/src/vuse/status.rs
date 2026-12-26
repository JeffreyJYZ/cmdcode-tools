use serde::Deserialize;
use std::time::Duration;

pub const TIMEOUT_MS: u64 = 8_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub limit_usd: Option<f64>,
    pub used_usd: Option<f64>,
    pub used_pct: Option<f64>,
    pub active: bool,
    pub started_at: Option<i64>,
    pub reset_at: Option<i64>,
    pub reset_at_iso: Option<String>,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    pub tier: String,
    pub tier_name: String,
    pub status: String,
    pub used_pct: f64,
    pub remaining_pct: f64,
    pub reset_at: Option<i64>,
    pub resets_at_iso: Option<String>,
    pub period_start: Option<i64>,
    pub period_end: Option<i64>,
    pub windows: Vec<Window>,
    pub granted_usd: Option<f64>,
    pub remaining_usd: Option<f64>,
    pub gateway_balance_usd: f64,
    pub total_used_usd: f64,
    pub window: Option<Window>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Unavailable {
    Disabled,
    NoCredential(String),
    NotLoggedIn(String),
    Timeout(u64),
    Malformed(String),
    Failed(String),
}

impl Unavailable {
    pub fn reason(&self) -> String {
        match self {
            Unavailable::Disabled => "API disabled (--no-api)".into(),
            Unavailable::NoCredential(s) => s.clone(),
            Unavailable::NotLoggedIn(s) => s.clone(),
            Unavailable::Timeout(ms) => format!("request timed out after {}s", ms / 1000),
            Unavailable::Malformed(s) => format!("malformed response: {s}"),
            Unavailable::Failed(s) => s.clone(),
        }
    }
    pub fn is_not_logged_in(&self) -> bool {
        matches!(self, Unavailable::NotLoggedIn(_))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Http(Box<Meter>),
    Unavailable(Unavailable),
}

impl Source {
    pub fn meter(&self) -> Option<&Meter> {
        match self {
            Source::Http(m) => Some(m.as_ref()),
            Source::Unavailable(_) => None,
        }
    }
    pub fn error(&self) -> Option<&Unavailable> {
        match self {
            Source::Http(_) => None,
            Source::Unavailable(u) => Some(u),
        }
    }
}

pub fn resolve(no_api: bool) -> Source {
    if no_api {
        return Source::Unavailable(Unavailable::Disabled);
    }
    let key = match crate::vuse::credentials::resolve() {
        Ok(k) => k,
        Err(e) => return Source::Unavailable(Unavailable::NoCredential(e)),
    };
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(TIMEOUT_MS))
        .build();
    let resp = match agent
        .get("https://ai-gateway.vercel.sh/v1/credits")
        .set("Authorization", &format!("Bearer {key}"))
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            return Source::Unavailable(if code == 401 || code == 403 {
                Unavailable::NotLoggedIn(format!("HTTP {code}: {body}"))
            } else {
                Unavailable::Failed(format!("HTTP {code}: {body}"))
            });
        }
        Err(e) => return Source::Unavailable(Unavailable::Failed(e.to_string())),
    };
    let body = match resp.into_string() {
        Ok(b) => b,
        Err(e) => return Source::Unavailable(Unavailable::Failed(e.to_string())),
    };
    parse(&body)
}

#[derive(Deserialize)]
struct RawWindow {
    limit: Option<String>,
    used: Option<String>,
    started_at: Option<String>,
    resets_at: Option<String>,
}

#[derive(Deserialize)]
struct RawTokenPass {
    granted: Option<String>,
    remaining: Option<String>,
    resets_at: Option<String>,
    window: Option<RawWindow>,
}

#[derive(Deserialize)]
struct RawCredits {
    balance: Option<String>,
    total_used: Option<String>,
    token_pass: Option<RawTokenPass>,
}

fn parse_iso(s: &str) -> Option<i64> {
    cmduse_core::dates::parse_iso_utc(s).map(|ms| ms as i64)
}

pub fn parse(body: &str) -> Source {
    let raw: RawCredits = match serde_json::from_str(body) {
        Ok(r) => r,
        Err(e) => return Source::Unavailable(Unavailable::Malformed(e.to_string())),
    };
    let tp = match raw.token_pass {
        Some(t) => t,
        None => return Source::Unavailable(Unavailable::Malformed("no token_pass".into())),
    };
    let granted: Option<f64> = tp.granted.as_deref().and_then(|s| s.parse().ok());
    let remaining: Option<f64> = tp.remaining.as_deref().and_then(|s| s.parse().ok());
    let resets_at_iso = tp.resets_at.clone();
    let resets_at = tp.resets_at.as_deref().and_then(parse_iso);
    let window = tp.window.map(|w| {
        let reset_iso = w.resets_at.clone();
        let started = w.started_at.as_deref().and_then(parse_iso);
        let reset = w.resets_at.as_deref().and_then(parse_iso);
        let limit = w.limit.as_deref().and_then(|s| s.parse::<f64>().ok());
        let used = w.used.as_deref().and_then(|s| s.parse::<f64>().ok());
        let used_str = w.used.as_deref().unwrap_or("0");
        let idle = started.is_none() && reset.is_none() && used_str == "0";
        let state = if idle {
            "idle".into()
        } else if started.is_some() {
            "active".into()
        } else {
            "none".into()
        };
        let active = state == "active";
        let used_pct = if active {
            match (used, limit) {
                (Some(u), Some(l)) if l > 0.0 => Some((u / l * 1000.0).round() / 10.0),
                _ => None,
            }
        } else {
            None
        };
        let used_usd = if idle { Some(0.0) } else { used };
        Window {
            limit_usd: limit,
            used_usd,
            used_pct,
            active,
            started_at: started,
            reset_at: reset,
            reset_at_iso: reset_iso,
            state,
        }
    });
    let used_pct_monthly = match (granted, remaining) {
        (Some(g), Some(r)) if g > 0.0 => ((g - r) / g * 1000.0).round() / 10.0,
        _ => 0.0,
    };
    let meter = Meter {
        tier: String::new(),
        tier_name: String::new(),
        status: "active".into(),
        used_pct: used_pct_monthly,
        remaining_pct: remaining
            .map(|r| granted.map(|g| r / g * 100.0).unwrap_or(0.0))
            .unwrap_or(0.0),
        reset_at: resets_at,
        resets_at_iso,
        period_start: None,
        period_end: resets_at,
        windows: vec![],
        granted_usd: granted,
        remaining_usd: remaining,
        gateway_balance_usd: raw
            .balance
            .as_deref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        total_used_usd: raw
            .total_used
            .as_deref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0),
        window,
    };
    Source::Http(Box::new(meter))
}

pub fn paid() -> Option<()> {
    None
}
