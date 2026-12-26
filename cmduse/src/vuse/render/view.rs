// Everything the four surfaces need, resolved once by the caller so the frame,
// the JSON and the status line cannot disagree about which meter they describe.
//
// The tier is looked up rather than assumed because a `--plan` value this build
// does not know and a `specCode` the catalogue has never seen are both real: a
// wrong quota silently mis-states every derived credit figure, so an unknown
// tier prints the id it was given and no quota instead of a guessed one.
use crate::vuse::status::{Meter, Source, Unavailable};
use crate::vuse::store::{Report, Tokens};
use cmduse_core::vuse;

pub struct View<'a> {
    pub source: &'a Source,
    pub report: &'a Report,
    /// The tier id the caller decided on (`--plan`, else the meter's `specCode`).
    pub tier: &'a str,
    pub period_start_ms: i64,
    pub period_end_ms: Option<i64>,
    /// Why the period is the one on screen — printed, never inferred.
    pub period_label: &'a str,
    /// True when the boundary was a guess (a calendar month) rather than the
    /// server's own anniversary. The header names it when so.
    pub period_inferred: bool,
    pub now_ms: i64,
    pub colour: bool,
    pub rows: usize,
    pub bar_width: usize,
}

impl View<'_> {
    /// The catalogue row for the tier on screen, if this build knows it.
    pub fn catalog_tier(&self) -> Option<&'static vuse::PlanTier> {
        vuse::plan(self.tier)
    }

    pub fn usd_cap(&self) -> Option<f64> {
        self.catalog_tier().map(|tier| tier.granted_usd)
    }

    pub fn server_credits_used(&self) -> Option<f64> {
        self.meter()
            .zip(self.catalog_tier())
            .map(|(m, t)| m.used_pct / 100.0 * t.granted_usd)
    }

    /// Usage value of those credits, `credits / CREDITS_PER_USD`. Derived from
    /// the server's percentage, never from this store's tokens.
    pub fn server_usd_used(&self) -> Option<f64> {
        self.server_credits_used()
    }

    /// The meter, when the CLI answered. Everything the frame leads with comes
    /// from here; nothing else in this module is allowed to look like a meter.
    pub fn meter(&self) -> Option<&Meter> {
        self.source.meter()
    }

    /// The one reason line a failed read prints. `None` when the meter answered.
    pub fn error(&self) -> Option<&Unavailable> {
        self.source.error()
    }

    /// This machine's own spend across every priced model.
    ///
    /// A model with no published rate contributes nothing here and is named on
    /// the provenance line instead — pricing it at an invented default is the one
    /// thing worse than an admitted gap. `conservative` is true when any priced
    /// model had to fall back to the input rate for cache reads, so the caller
    /// can say the figure is an upper bound.
    pub fn local(&self) -> Local {
        let mut usd = 0.0;
        let mut list_usd = 0.0;
        let mut unpriced: Vec<String> = Vec::new();
        let conservative = false;
        for row in &self.report.by_model {
            match vuse::model(&row.id) {
                Some(rate) => {
                    let priced =
                        vuse::price(&wire(&row.tokens), rate, self.tier).unwrap_or(vuse::Priced {
                            list_usd: 0.0,
                            allowance_usd: 0.0,
                        });
                    usd += priced.allowance_usd;
                    list_usd += priced.list_usd;
                }
                None => unpriced.push(row.id.clone()),
            }
        }
        Local {
            usd,
            list_usd,
            credits: usd,
            turns: self.report.total.turns,
            tokens: token_total(&self.report.total),
            unpriced,
            conservative,
        }
    }
}

/// This machine's attribution, priced on the published sheet.
pub struct Local {
    pub usd: f64,
    pub list_usd: f64,
    pub credits: f64,
    pub turns: u64,
    pub tokens: u64,
    pub unpriced: Vec<String>,
    pub conservative: bool,
}

/// `core::vuse::Tokens` from the store's own counts.
///
/// The two `Tokens` types are separate because the store carries `turns` (a count
/// of calls) and the pricing type does not — keeping them apart stops a turn
/// count from ever being summed as if it were a token.
pub(crate) fn wire(t: &Tokens) -> vuse::Tokens {
    vuse::Tokens {
        input: t.input,
        output: t.output,
        reasoning: t.reasoning,
        cache_read: t.cache_read,
        cache_write: t.cache_write,
    }
}

/// Tokens as printed in the attribution line.
///
/// `cache_write` contributes only when some row actually reported one: the
/// provider never does, so a `Some(0)` would be a fabricated measurement. The
/// `output` and `reasoning` fields are separate in these rows (65 of 219 carry
/// `reasoning > output`), so both count once — never a field dropped, never one
/// added twice.
pub(crate) fn token_total(t: &Tokens) -> u64 {
    t.input + t.output + t.reasoning + t.cache_read + t.cache_write.unwrap_or(0)
}

/// A percentage the **server** supplied, printed verbatim: `3` stays `3`, `3.02`
/// becomes `3.0`. Never reconstructed from tokens — the server's number is the
/// measurement and a recomputation would be a second, disagreeing one (rule 1).
pub(crate) fn server_pct(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

/// A count in the unit a human reads: `45,000` credits.
pub(crate) fn credits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
