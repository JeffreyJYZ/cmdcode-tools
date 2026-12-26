// OpenDesign's real window meter, read from the Vela control plane.
//
// `GET /api/v1/workspaces/{ws}/billing/snapshot` needs a console **session
// cookie**, and a cookie is a thing the user must paste. The desktop app does
// not use that route at all: it shells out to the `vela` CLI it ships with
// (`Contents/Resources/open-design/bin/vela`), which already holds the account's
// own credential, and prints JSON:
//
//   vela team-projects list                      -> {"workspaceId":"bojo3…"}
//   vela billing preflight --workspace-id <ws> --format json
//
// The second call answers `codingPlan.windows[]` — the same 5-hour and 7-day
// blocks the console draws, with the server's own `resetsAt`:
//
//   {"schemaVersion":1,"workspaceId":"…","workspaceMemberId":"…","modelId":null,
//    "generatedAt":"2026-12-02T05:01:34.124Z","balanceUsd":"-0.0074",
//    "codingPlan":{"workspaceId":"…","eligible":true,"tier":"go","windows":[
//      {"policyId":"…","durationSeconds":18000,"resetMode":"anchored_recurring",
//       "usedCredits":"19878","limitCredits":"50000","remainingCredits":"30122",
//       "windowStart":"2026-12-02T04:21:22.000Z","resetsAt":"2026-12-02T09:21:22.000Z"},
//      {"policyId":"…","durationSeconds":604800,"resetMode":"anchored_recurring",
//       "usedCredits":"103802","limitCredits":"150000","remainingCredits":"46198",
//       "windowStart":"2026-11-30T13:21:22.000Z","resetsAt":"2026-12-07T13:21:22.000Z"}]},
//    "modelCovered":true,"funding":"coding_plan"}
//
// So a machine with the app installed needs **no cookie at all**: the credential
// is the CLI's own session, which is why this lane shells out instead of asking
// the user to paste anything.
//
// Shelling out, not HTTP, for the same reason `arkuse` shells out to `arkcli`:
// the CLI already owns the sign-in, the profile and the upstream host, so a
// second credential path here would be a second thing to keep working. Finding
// and running the binary lives in `vela_run`; this module owns the wire shape.
/// The windows the plan publishes, matched by **duration** rather than by
/// array order — a server that reorders or adds a policy must not move the
/// figures onto the wrong row. A billing month is 28–31 days.
pub const FIVE_HOUR_SECS: i64 = 5 * 3600;
pub const WEEKLY_SECS: i64 = 7 * 86_400;
pub const MONTH_MIN_SECS: i64 = 28 * 86_400;
pub const MONTH_MAX_SECS: i64 = 31 * 86_400;

/// A remote read plus a process spawn. Measured 0.4 s when healthy, but 1 run in
/// 4 hit 5 s exactly — the child is sometimes slow to start — so the **first**
/// call in a process gets a longer budget and steady-state calls a shorter one.
/// The first call is the cold one: the OS has not cached the 19 MB binary yet.
pub const TIMEOUT_MS: u64 = 8_000;

/// Steady state, once the binary is warm. A watch tick repaints every 5 s, so a
/// sample that takes longer than this is not worth waiting for — the previous
/// good figure stays on screen (`keep_last`) instead.
pub const STEADY_TIMEOUT_MS: u64 = 4_000;

/// `billing summary` is a network call to the same host as the preflight —
/// measured 0.4 s when fast, but it timed out at 2 s once on this machine while
/// the preflight beside it answered, which silently cost the plan's billing
/// month. 4 s leaves it room while staying inside the 5 s watch interval.
pub const SUMMARY_TIMEOUT_MS: u64 = 4_000;

/// One window as the control plane reports it. Credits are decimal **strings**
/// on the wire (`"19878"`) — the same precision trap `balanceUsd` has — so each
/// is parsed rather than typed as a number.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub policy_id: String,
    pub duration_secs: i64,
    pub used_credits: f64,
    pub limit_credits: f64,
    pub remaining_credits: f64,
    pub window_start: Option<String>,
    pub resets_at: Option<String>,
}

impl Window {
    /// Which published cap this window is: `5h`, `7d`, `month`, or a length the
    /// plan added that this build does not know.
    pub fn kind(&self) -> String {
        match self.duration_secs {
            FIVE_HOUR_SECS => "5h".to_string(),
            WEEKLY_SECS => "7d".to_string(),
            secs if (MONTH_MIN_SECS..=MONTH_MAX_SECS).contains(&secs) => "month".to_string(),
            secs => format!("{secs}s"),
        }
    }
    pub fn label(&self) -> &'static str {
        match self.duration_secs {
            FIVE_HOUR_SECS => "5-hour",
            WEEKLY_SECS => "Weekly",
            secs if (MONTH_MIN_SECS..=MONTH_MAX_SECS).contains(&secs) => "Monthly",
            _ => "Window",
        }
    }
    pub fn is_month(&self) -> bool {
        (MONTH_MIN_SECS..=MONTH_MAX_SECS).contains(&self.duration_secs)
    }
    /// A window the plan has not opened yet answers `windowStart: null` and
    /// `resetsAt: null`. That is an unstarted block, not a spent one: it has no
    /// reset to count down, and its full limit is still available.
    pub fn unstarted(&self) -> bool {
        self.window_start.is_none() && self.resets_at.is_none()
    }
    /// `14:21Z` from the server's ISO instant — never from a local clock.
    pub fn reset_label(&self) -> Option<String> {
        let ms = self
            .resets_at
            .as_deref()
            .and_then(cmduse_core::dates::parse_iso_utc)? as i64;
        let sec = ms.div_euclid(1000).rem_euclid(86_400);
        Some(format!("{:02}:{:02}Z", sec / 3600, (sec % 3600) / 60))
    }
    pub fn left_pct(&self) -> Option<f64> {
        (self.limit_credits > 0.0).then_some(self.remaining_credits / self.limit_credits * 100.0)
    }
    /// The server's own used figure, so a consumer never has to subtract.
    pub fn used_pct(&self) -> Option<f64> {
        self.left_pct().map(|left| 100.0 - left)
    }
}

/// The preflight answer, reduced to the fields a dashboard reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meter {
    pub plan_tier: Option<String>,
    pub balance_usd: Option<f64>,
    pub generated_at: Option<String>,
    pub workspace: Option<String>,
    /// How the plan funds the next turn: `coding_plan`, `wallet`, `gateway`.
    pub funding: Option<String>,
    pub model_covered: Option<bool>,
    pub windows: Vec<Window>,
}

/// The subscription record from `billing summary`: the tier, the billing period
/// and whether the plan is actually active. The preflight carries the windows
/// but not the period, so this is the only source for a month boundary the plan
/// itself anchors.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub plan_tier: Option<String>,
    pub status: Option<String>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub cancel_at_period_end: bool,
    pub interval: Option<String>,
}

impl Summary {
    pub fn active(&self) -> bool {
        self.status.as_deref() == Some("active")
    }
}

impl Meter {
    pub fn five_hour(&self) -> Option<&Window> {
        self.windows.iter().find(|w| w.kind() == "5h")
    }
    pub fn weekly(&self) -> Option<&Window> {
        self.windows.iter().find(|w| w.kind() == "7d")
    }
    /// The billing month, when the plan publishes one as a window. Matched by
    /// duration, never by position.
    pub fn month(&self) -> Option<&Window> {
        self.windows.iter().find(|w| w.is_month())
    }
}

/// A named failure, never a zero and never a crash.
#[derive(Debug, Clone, PartialEq)]
pub enum Unavailable {
    /// `$OD_VELA_BIN`/the bundled path does not exist, or `vela` exited `NotFound`.
    CliMissing(String),
    /// `--no-api`: the caller asked for no network.
    Disabled,
    /// No workspace id could be resolved (no flag, no `$OD_WORKSPACE`, no row in
    /// the app store, and the CLI did not know one either). Its own variant so
    /// the reason names the missing input rather than the CLI.
    NoWorkspace,
    /// The CLI answered `403 workspace_forbidden` — a real id it is not allowed
    /// to read. Distinct from a missing id and from a missing binary: the user
    /// can fix this by picking a workspace they belong to.
    Forbidden(String),
    /// The CLI answered with an error. Its words are safe to show: they name the
    /// failure, never the credential.
    Failed(String),
}

impl Unavailable {
    pub fn reason(&self) -> String {
        match self {
            Unavailable::CliMissing(path) => format!("vela CLI not found ({path})"),
            Unavailable::Disabled => "API disabled (--no-api)".into(),
            Unavailable::NoWorkspace => crate::oduse::meter_resolve::NO_WORKSPACE_REASON.into(),
            Unavailable::Forbidden(ws) => format!("workspace not accessible ({ws})"),
            Unavailable::Failed(why) => format!("vela: {why}"),
        }
    }
    /// A 403 is the one failure a caller can act on by naming another workspace.
    pub fn is_forbidden(&self) -> bool {
        matches!(self, Unavailable::Forbidden(_))
    }
}

/// `billing summary` is a flat object: `membershipTier`, `subscriptionStatus`,
/// `subscriptionCurrentPeriodStart/End`, `subscriptionCancelAtPeriodEnd`.
pub fn parse_summary(body: &str) -> Result<Summary, Unavailable> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| Unavailable::Failed(format!("parse: {e}")))?;
    Ok(Summary {
        plan_tier: text(&value, "membershipTier"),
        status: text(&value, "subscriptionStatus"),
        period_start: text(&value, "subscriptionCurrentPeriodStart"),
        period_end: text(&value, "subscriptionCurrentPeriodEnd"),
        cancel_at_period_end: value
            .get("subscriptionCancelAtPeriodEnd")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        interval: text(&value, "billingInterval"),
    })
}

/// Parse a preflight body. Every window's figures are decimal strings; a JSON
/// number is accepted too so a wire change does not blank the meter, but the
/// documented form is the string.
pub fn parse(body: &str, workspace: Option<&str>) -> Result<Meter, Unavailable> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| Unavailable::Failed(format!("parse: {e}")))?;
    // `codingPlan` is absent when the account has no Coding Plan at all, which
    // is a real answer (a plain wallet account) rather than a parse fault.
    let plan = value.get("codingPlan").filter(|p| !p.is_null());
    let windows = plan
        .and_then(|p| p.get("windows"))
        .and_then(|w| w.as_array())
        .map(|list| list.iter().filter_map(window).collect::<Vec<_>>())
        .unwrap_or_default();
    let meter = Meter {
        plan_tier: plan
            .and_then(|p| p.get("tier"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
        balance_usd: value.get("balanceUsd").and_then(number),
        generated_at: text(&value, "generatedAt"),
        workspace: workspace
            .map(str::to_string)
            .or_else(|| text(&value, "workspaceId")),
        funding: text(&value, "funding"),
        model_covered: value.get("modelCovered").and_then(|v| v.as_bool()),
        windows,
    };
    Ok(meter)
}

/// One window, or `None` when it carries no usable limit. A window without a
/// positive limit cannot be a percentage of anything, so it is dropped rather
/// than printed as `0% of 0`.
fn window(value: &serde_json::Value) -> Option<Window> {
    // `limitCredits` must be a positive integer string: the app's own validator
    // rejects `"0"` and a non-integer, so a payload that fails it is not a window
    // this build can trust.
    let limit = value.get("limitCredits").and_then(number)?;
    if limit <= 0.0 || limit.fract() != 0.0 {
        return None;
    }
    let used = value.get("usedCredits").and_then(number)?;
    let remaining = value
        .get("remainingCredits")
        .and_then(number)
        .unwrap_or_else(|| (limit - used).max(0.0));
    // An unstarted block reports null for both stamps; `text` already drops a
    // null, so the window keeps them as `None` and `unstarted()` reads them.
    Some(Window {
        policy_id: text(value, "policyId").unwrap_or_default(),
        duration_secs: value.get("durationSeconds").and_then(|v| v.as_i64())?,
        used_credits: used,
        limit_credits: limit,
        remaining_credits: remaining,
        window_start: text(value, "windowStart"),
        resets_at: text(value, "resetsAt"),
    })
}

/// A decimal string (`"19878"`, `"-0.0074"`) or a JSON number.
fn number(value: &serde_json::Value) -> Option<f64> {
    value
        .as_str()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .or_else(|| value.as_f64())
        .filter(|n| n.is_finite())
}

fn text(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}
