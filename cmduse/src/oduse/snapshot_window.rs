// One window from a server answer — either route's, reduced to one type.
//
// The server supplies the credits and the reset instant; the dollar figures are
// derived through `CREDIT_TO_USD`, never substituted for the raw counts. The
// window's `kind` is matched from its **duration** by the parser that read it
// (18000 s -> `5h`, 604800 s -> `7d`, 28–31 d -> `month`), so a reordered or
// extended policy list cannot move a figure onto the wrong row.
use super::snapshot::CREDIT_TO_USD;

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub kind: String,
    pub remaining_credits: f64,
    pub limit_credits: f64,
    pub window_start: Option<String>,
    pub resets_at: Option<String>,
}

impl Window {
    pub fn used_credits(&self) -> f64 {
        (self.limit_credits - self.remaining_credits).max(0.0)
    }
    pub fn used_usd(&self) -> f64 {
        self.used_credits() * CREDIT_TO_USD
    }
    pub fn limit_usd(&self) -> f64 {
        self.limit_credits * CREDIT_TO_USD
    }
    pub fn remaining_usd(&self) -> f64 {
        self.remaining_credits * CREDIT_TO_USD
    }
    pub fn left_pct(&self) -> Option<f64> {
        (self.limit_credits > 0.0).then_some(self.remaining_credits / self.limit_credits * 100.0)
    }
    /// The server's own used share: the figure the console prints, so a reader
    /// never has to subtract.
    pub fn used_pct(&self) -> Option<f64> {
        self.left_pct().map(|left| 100.0 - left)
    }
    /// A block that has not opened yet answers no start and no reset. It is
    /// unspent, not empty, and it has no instant to count down — so the frame
    /// says "not started" rather than inventing a reset.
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
    pub fn label(&self) -> &'static str {
        match self.kind.as_str() {
            "5h" => "5-hour",
            "7d" => "Weekly",
            "month" => "Monthly",
            _ => "Window",
        }
    }
}
