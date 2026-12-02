//! Command Code API wire shapes shared by the CLI and the Zed extension.
//! Field names map to the JSON via camelCase rename.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub monthly_credits: f64,
    #[serde(default)]
    pub purchased_credits: f64,
    #[serde(default)]
    pub free_credits: f64,
}

/// The earliest epoch-ms value that can be a real instant (2001-09-09T01:46:40Z).
/// Anything below it is a sentinel, never a date: the billing API sends `0` for
/// "this window reported no reset instant", and a `Some(0.0)` reachable from a
/// parsed body is a trap for every consumer — `rel_time` calls it `resetting…`
/// and a countdown calls it `now`, so the frame claims a reset that never
/// happened. Normalising here means no renderer has to know the sentinel.
pub const MIN_PLAUSIBLE_EPOCH_MS: f64 = 1_000_000_000_000.0;

/// `Some(ms)` only when `ms` can actually be an instant; absence, `0`, a
/// negative, a non-finite or anything below [`MIN_PLAUSIBLE_EPOCH_MS`] is
/// `None`. The single predicate the deserializer and every renderer share, so a
/// hand-built window cannot carry the sentinel past the wire boundary either.
pub fn plausible_reset(reset_at: Option<f64>) -> Option<f64> {
    reset_at.filter(|ms| ms.is_finite() && *ms >= MIN_PLAUSIBLE_EPOCH_MS)
}

/// Deserialize a reset instant, dropping anything that cannot be one: absent,
/// `null`, `0`, negative, non-finite, or below [`MIN_PLAUSIBLE_EPOCH_MS`].
/// Absence is the honest value — a window whose reset was never reported has no
/// reset to count down to.
fn plausible_epoch<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(plausible_reset(Option::<f64>::deserialize(deserializer)?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub used: f64,
    pub cap: f64,
    #[serde(default)]
    pub exceeded: bool,
    #[serde(default, deserialize_with = "plausible_epoch")]
    pub reset_at: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WindowLimits {
    #[serde(default)]
    pub five_hour: Option<Window>,
    #[serde(default)]
    pub weekly: Option<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditsResp {
    pub credits: Credits,
    #[serde(default)]
    pub window_limits: WindowLimits,
}

#[derive(Deserialize)]
pub struct SubscriptionsResp {
    #[serde(default)]
    pub data: Option<SubData>,
}

impl SubscriptionsResp {
    /// The subscription data, or a "none/free" placeholder when the API
    /// returns no `data` block.
    pub fn data_or_free(self) -> SubData {
        self.data.unwrap_or(SubData {
            status: "none".into(),
            plan_id: "free".into(),
            current_period_end: None,
            current_period_start: None,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubData {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub plan_id: String,
    #[serde(default)]
    pub current_period_end: Option<String>,
    #[serde(default)]
    pub current_period_start: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageSummary {
    // Option so a partial/unavailable summary renders as "—" rather than a
    // fake 0. Callers that aggregate treat None as 0.
    #[serde(default)]
    pub total_count: Option<u64>,
    #[serde(default)]
    pub total_cost: Option<f64>,
    #[serde(default)]
    pub success_rate: Option<f64>,
    #[serde(default)]
    pub total_tokens_in: Option<u64>,
    #[serde(default)]
    pub total_tokens_out: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(json: &str) -> Window {
        serde_json::from_str(json).expect("window parses")
    }

    #[test]
    fn a_zero_reset_sentinel_is_absence_not_the_epoch() {
        // The billing API sends `resetAt: 0` for a window that reported no
        // reset instant; keeping it would make every renderer count down to
        // 1970 and print a reset that never happened.
        let w = window(r#"{"used":0,"cap":14,"exceeded":false,"resetAt":0}"#);
        assert_eq!(w.reset_at, None, "0 must normalize to None");
    }

    #[test]
    fn every_implausible_reset_is_absence() {
        for raw in ["null", "-1", "0.0", "-1796385191420", "999999999999"] {
            let w = window(&format!(r#"{{"used":1,"cap":2,"resetAt":{raw}}}"#));
            assert_eq!(w.reset_at, None, "resetAt {raw} must be None");
        }
        // An absent key is absence too (the `default` case).
        let w = window(r#"{"used":1,"cap":2}"#);
        assert_eq!(w.reset_at, None);
    }

    #[test]
    fn a_real_reset_instant_survives_unchanged() {
        let w = window(r#"{"used":8.5,"cap":35,"resetAt":1796385191420}"#);
        assert_eq!(
            w.reset_at,
            Some(1_796_385_191_420.0),
            "a real instant is kept"
        );
        // The earliest plausible millisecond boundary is kept as well.
        let edge = window(r#"{"used":1,"cap":2,"resetAt":1000000000000}"#);
        assert_eq!(edge.reset_at, Some(MIN_PLAUSIBLE_EPOCH_MS));
    }

    #[test]
    fn window_limits_normalize_both_windows() {
        let limits: WindowLimits = serde_json::from_str(
            r#"{"fiveHour":{"used":0,"cap":14,"resetAt":0},
                "weekly":{"used":8.5,"cap":35,"resetAt":1796385191420}}"#,
        )
        .expect("limits parse");
        assert_eq!(limits.five_hour.as_ref().and_then(|w| w.reset_at), None);
        assert_eq!(
            limits.weekly.as_ref().and_then(|w| w.reset_at),
            Some(1_796_385_191_420.0)
        );
    }
}
