// One group's accumulating figures — a day, an hour, a model, or a session.
//
// `cache_write` stays `Option` all the way through: a group of turns that never
// reported a write has no write figure, which is not the same as zero.
#[derive(Debug, Clone, Copy, Default)]
pub struct Totals {
    pub usd: f64,
    pub list_usd: f64,
    pub turns: u64,
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,
}

impl Totals {
    /// Fold one priced turn in.
    ///
    /// `reasoning` is accumulated for display and is **not** added to the output
    /// column a second time: `core::vuse::price` already bills it inside the
    /// output bucket, and `usd` is that function's own figure. Adding it here
    /// would double-count every thinking token.
    pub fn add(&mut self, turn: &super::turn::Turn) {
        self.turns += turn.tokens.turns;
        self.input += turn.tokens.input;
        self.output += turn.tokens.output;
        self.reasoning += turn.tokens.reasoning;
        self.cache_read += turn.tokens.cache_read;
        self.cache_write = merge_write(self.cache_write, turn.tokens.cache_write);
        self.usd += turn.priced.map(|p| p.allowance_usd).unwrap_or(0.0);
        self.list_usd += turn.priced.map(|p| p.list_usd).unwrap_or(0.0);
    }

    pub fn merge(&mut self, other: &Totals) {
        self.turns += other.turns;
        self.usd += other.usd;
        self.list_usd += other.list_usd;
        self.input += other.input;
        self.output += other.output;
        self.reasoning += other.reasoning;
        self.cache_read += other.cache_read;
        self.cache_write = merge_write(self.cache_write, other.cache_write);
    }

    /// The displayed token total: every column that exists. Matching
    /// `store::Tokens::total` — `reasoning` is carried, not summed.
    pub fn total_tokens(&self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write.unwrap_or(0)
    }

    /// The machine shape, the same vocabulary every binary in this crate uses.
    /// `cacheWrite` is `null` when the provider never reported one.
    ///
    /// The money keys are `costUsd` and `listCostUsd`.
    /// prices local tokens at published Vercel Token Pass rates.
    /// cache rate), so it is a ceiling on the plan's usage value, not a bill.
    /// A consumer reading `cost` would print a number ~6× the server's own.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "requests": self.turns,
            "tokensIn": self.input,
            "tokensOut": self.output,
            "reasoning": self.reasoning,
            "cacheRead": self.cache_read,
            "cacheWrite": self.cache_write,
            "costUsd": self.usd,
            "listCostUsd": self.list_usd,
        })
    }
}

/// A reported write survives an unreported sibling: `None` means "not measured",
/// so it must never erase a figure another row did report.
fn merge_write(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a + b),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}
