// Reading the raw turns, priced at their own instant.
//
// Why this reads instead of only calling `store::read`: that function returns
// aggregates (`by_model`/`by_session`) and keeps only `last_seen_ms` per group,
// so the day and hour buckets a `daily` report needs cannot be recovered from
// it. The turns come from the same public readers `store` already uses —
// `ocuse::db::read_with` for the opencode store (with `store::is_plan_provider`
// as the predicate) and `stores::read` for the `pi` / `dsh` logs — so the v1/v2
// payload parsing and the zstd handling stay where they live.
use crate::render::compact;
use crate::stores;
use crate::vuse::store::{self, Tokens};

/// One model call, priced at its own instant.
///
/// `priced` is `None` when the model has no published rate: that is a gap to
/// report, not a zero to print. Peak is resolved per turn rather than per report,
/// because a single day can contain both halves of the block and a report-wide
/// flag would misprice one of them.
#[derive(Debug, Clone)]
pub struct Turn {
    pub at_ms: i64,
    pub session: String,
    pub model: String,
    pub tokens: Tokens,
    pub priced: Option<cmduse_core::vuse::Priced>,
}

impl Turn {
    /// Price one call on the published sheet. A model the sheet does not carry
    /// stays unpriced, and no sibling's rate is borrowed for it.
    pub fn price(model: &str, at_ms: i64, tokens: Tokens, plan_id: &str) -> Turn {
        let plan = plan_id.to_string();
        let priced = cmduse_core::vuse::model(model).and_then(|rate| {
            let raw = cmduse_core::vuse::Tokens {
                input: tokens.input,
                output: tokens.output,
                reasoning: tokens.reasoning,
                cache_read: tokens.cache_read,
                cache_write: tokens.cache_write,
            };
            cmduse_core::vuse::price(&raw, rate, &plan)
        });
        Turn {
            at_ms,
            session: String::new(),
            model: model.to_string(),
            tokens,
            priced,
        }
    }
}

/// Everything read for one report.
#[derive(Debug, Default)]
pub struct Loaded {
    pub turns: Vec<Turn>,
    /// Model id -> tokens, for every call this window could not price. Named on
    /// a provenance line rather than priced at an invented rate or at zero.
    unpriced: std::collections::BTreeMap<String, Tokens>,
    /// Which stores actually answered (`opencode`, `pi`, `dsh`), never assumed.
    pub sources: Vec<String>,
}

impl Loaded {
    pub fn push(&mut self, turn: Turn) {
        if turn.priced.is_none() {
            let entry = self.unpriced.entry(turn.model.clone()).or_default();
            entry.turns += turn.tokens.turns;
            entry.input += turn.tokens.input;
            entry.output += turn.tokens.output;
            entry.reasoning += turn.tokens.reasoning;
            entry.cache_read += turn.tokens.cache_read;
            entry.cache_write = match (entry.cache_write, turn.tokens.cache_write) {
                (Some(a), Some(b)) => Some(a + b),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
        }
        self.turns.push(turn);
    }

    /// Was this model left unpriced? The table asks before printing a cost.
    pub fn is_unpriced(&self, model: &str) -> bool {
        self.unpriced.contains_key(model)
    }

    fn note_source(&mut self, source: &str) {
        if !self.sources.iter().any(|s| s == source) {
            self.sources.push(source.to_string());
        }
    }

    /// The provenance line, or nothing when every call was priced.
    pub fn unpriced_note(&self) -> String {
        if self.unpriced.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self
            .unpriced
            .iter()
            .map(|(id, t)| format!("{id} ({} turns, {} tokens)", t.turns, compact(t.total())))
            .collect();
        format!("unpriced, no published rate: {}", names.join(", "))
    }
}

/// Read every turn at or after `since_ms`, priced.
///
/// `since_ms` is a **read cutoff**, not a window: the caller decides which
/// period it is describing. An absent or unreadable store contributes no turns
/// rather than failing — an empty report is the honest answer for a machine that
/// has never run the plan, and `Loaded::sources` then stays empty so a renderer
/// cannot claim the plan spent nothing.
pub fn load(since_ms: i64, plan_id: &str) -> Loaded {
    let plan_id = plan_id.to_string();
    let mut loaded = Loaded::default();

    // The opencode store: the same read `store::read` performs, with its own
    // vendor-prefix predicate so a second profile is not dropped.
    let rows = crate::ocuse::db::read_with(&store::default_path(), since_ms, |provider| {
        store::is_plan_provider(provider)
    })
    .unwrap_or_default();
    if !rows.is_empty() {
        loaded.note_source(crate::stores::OPENCODE);
    }
    for row in rows {
        if !cmduse_core::vuse::is_featured(&row.model) {
            continue;
        }
        let tokens = Tokens {
            turns: 1,
            input: row.input,
            output: row.output,
            reasoning: row.reasoning,
            cache_read: row.cache_read,
            // Same rule the store applies: `0` is "not reported" for this
            // provider, so only a non-zero figure becomes a measurement.
            cache_write: (row.cache_write > 0).then_some(row.cache_write),
        };
        let mut turn = Turn::price(&row.model, row.at_ms, tokens, &plan_id);
        turn.session = row.session;
        loaded.push(turn);
    }

    // The `pi` / `dsh` logs, filtered to this plan's providers.
    for turn in stores::read(&stores::Dirs::from_env(), since_ms) {
        if !store::is_plan_provider(&turn.provider) {
            continue;
        }
        if !cmduse_core::vuse::is_featured(&turn.model) {
            continue;
        }
        loaded.note_source(turn.client);
        let tokens = Tokens {
            turns: 1,
            input: turn.input,
            output: turn.output,
            reasoning: turn.reasoning,
            cache_read: turn.cache_read,
            cache_write: (turn.cache_write > 0).then_some(turn.cache_write),
        };
        let mut priced = Turn::price(&turn.model, turn.at_ms, tokens, &plan_id);
        priced.session = turn.session;
        loaded.push(priced);
    }

    loaded
}
