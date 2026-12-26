// Vercel Token Pass: plan tiers, model rates, and the allowance math.
//
// Data lives in `core/vuse.json`; the statics below mirror it. `core/tests/vuse.rs`
// parses the JSON and asserts every field, so the two cannot drift.
//
// `price` bills list-price dollars: input at the input rate, output + reasoning at
// the output rate, cache read at the cache rate, cache write (when present) at the
// input rate (unpublished, conservative). `allowance_usd` = list_usd / multiplier.

pub const SOURCE: &str = "vercel-token-pass";
pub const DEFAULT_PLAN: &str = "token-pass";

pub const VUSE_JSON: &str = include_str!("../vuse.json");

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelRate {
    pub id: &'static str,
    pub name: &'static str,
    pub input_usd_per_m: f64,
    pub cache_read_usd_per_m: f64,
    pub output_usd_per_m: f64,
    pub multiplier_token_pass: f64,
    pub multiplier_token_pass_plus: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanTier {
    pub id: &'static str,
    pub name: &'static str,
    pub price_usd: f64,
    pub granted_usd: f64,
    pub five_hour_fraction: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Priced {
    pub list_usd: f64,
    pub allowance_usd: f64,
}

static PLANS: &[PlanTier] = &[
    PlanTier {
        id: "token-pass",
        name: "Token Pass",
        price_usd: 5.0,
        granted_usd: 5.0,
        five_hour_fraction: Some(0.2),
    },
    PlanTier {
        id: "token-pass-plus",
        name: "Token Pass Plus",
        price_usd: 20.0,
        granted_usd: 20.0,
        five_hour_fraction: None,
    },
];

static MODELS: &[ModelRate] = &[
    ModelRate {
        id: "moonshotai/kimi-k3",
        name: "Kimi K3",
        input_usd_per_m: 3.0,
        cache_read_usd_per_m: 0.3,
        output_usd_per_m: 15.0,
        multiplier_token_pass: 5.0,
        multiplier_token_pass_plus: 2.5,
    },
    ModelRate {
        id: "moonshotai/kimi-k3.1-pro",
        name: "Kimi K3.1 Pro",
        input_usd_per_m: 2.0,
        cache_read_usd_per_m: 0.2,
        output_usd_per_m: 10.0,
        multiplier_token_pass: 5.0,
        multiplier_token_pass_plus: 2.5,
    },
    ModelRate {
        id: "zai/glm-5.3",
        name: "GLM 5.3",
        input_usd_per_m: 1.4,
        cache_read_usd_per_m: 0.26,
        output_usd_per_m: 4.4,
        multiplier_token_pass: 20.0,
        multiplier_token_pass_plus: 10.0,
    },
    ModelRate {
        id: "zai/glm-5.3-flash",
        name: "GLM 5.3 Flash",
        input_usd_per_m: 0.15,
        cache_read_usd_per_m: 0.03,
        output_usd_per_m: 0.5,
        multiplier_token_pass: 5.0,
        multiplier_token_pass_plus: 2.5,
    },
    ModelRate {
        id: "zai/glm-5.4",
        name: "GLM 5.4",
        input_usd_per_m: 1.2,
        cache_read_usd_per_m: 0.22,
        output_usd_per_m: 4.0,
        multiplier_token_pass: 15.0,
        multiplier_token_pass_plus: 7.5,
    },
    ModelRate {
        id: "deepseek/deepseek-v4.1-flash",
        name: "DeepSeek V4.1 Flash",
        input_usd_per_m: 0.15,
        cache_read_usd_per_m: 0.003,
        output_usd_per_m: 0.6,
        multiplier_token_pass: 10.0,
        multiplier_token_pass_plus: 5.0,
    },
    ModelRate {
        id: "deepseek/deepseek-v4.1-flash-1017",
        name: "DeepSeek V4.1 Flash 1017",
        input_usd_per_m: 0.15,
        cache_read_usd_per_m: 0.003,
        output_usd_per_m: 0.6,
        multiplier_token_pass: 10.0,
        multiplier_token_pass_plus: 5.0,
    },
    ModelRate {
        id: "deepseek/deepseek-v4.1-flash-1214",
        name: "DeepSeek V4.1 Flash 1214",
        input_usd_per_m: 0.15,
        cache_read_usd_per_m: 0.003,
        output_usd_per_m: 0.6,
        multiplier_token_pass: 10.0,
        multiplier_token_pass_plus: 5.0,
    },
    ModelRate {
        id: "amazon/ergo-1.0",
        name: "Amazon Ergo 1.0",
        input_usd_per_m: 1.0,
        cache_read_usd_per_m: 0.03,
        output_usd_per_m: 3.0,
        multiplier_token_pass: 5.0,
        multiplier_token_pass_plus: 2.5,
    },
];

pub fn plans() -> &'static [PlanTier] {
    PLANS
}

pub fn plan(id: &str) -> Option<&'static PlanTier> {
    PLANS.iter().find(|p| p.id == id)
}

pub fn models() -> &'static [ModelRate] {
    MODELS
}

pub fn model(id: &str) -> Option<&'static ModelRate> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn is_featured(id: &str) -> bool {
    MODELS.iter().any(|m| m.id == id)
}

pub fn multiplier(model: &ModelRate, plan_id: &str) -> Option<f64> {
    match plan_id {
        "token-pass" => Some(model.multiplier_token_pass),
        "token-pass-plus" => Some(model.multiplier_token_pass_plus),
        _ => None,
    }
}

pub fn equivalent_list_usd(plan: &PlanTier, model: &ModelRate) -> Option<f64> {
    multiplier(model, plan.id).map(|m| plan.price_usd * m)
}

pub fn price(tokens: &Tokens, model: &ModelRate, plan_id: &str) -> Option<Priced> {
    let m = multiplier(model, plan_id)?;
    let per_m = |tokens: u64, usd_per_m: f64| tokens as f64 / 1_000_000.0 * usd_per_m;
    let list_usd = per_m(tokens.input, model.input_usd_per_m)
        + per_m(tokens.output + tokens.reasoning, model.output_usd_per_m)
        + per_m(tokens.cache_read, model.cache_read_usd_per_m)
        + per_m(tokens.cache_write.unwrap_or(0), model.input_usd_per_m);
    Some(Priced {
        list_usd,
        allowance_usd: list_usd / m,
    })
}

pub fn infer_plan(granted_usd: Option<f64>, window_present: bool) -> &'static str {
    if window_present {
        return "token-pass";
    }
    match granted_usd {
        Some(g) if g >= 15.0 => "token-pass-plus",
        _ => "token-pass",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_lookup() {
        assert_eq!(plans().len(), 2);
        for p in plans() {
            assert_eq!(plan(p.id), Some(p));
        }
        assert!(plan("nope").is_none());
    }

    #[test]
    fn models_lookup() {
        assert_eq!(models().len(), 9);
        for m in models() {
            assert_eq!(model(m.id), Some(m));
            assert!(is_featured(m.id));
        }
        assert!(!is_featured("reflection/beam-free"));
    }

    #[test]
    fn multiplier_unknown_plan_none() {
        let m = model("moonshotai/kimi-k3").unwrap();
        assert!(multiplier(m, "nope").is_none());
    }

    #[test]
    fn price_basic() {
        let m = model("zai/glm-5.3").unwrap();
        let t = Tokens {
            input: 1_000_000,
            output: 1_000_000,
            reasoning: 0,
            cache_read: 0,
            cache_write: None,
        };
        let p = price(&t, m, "token-pass").unwrap();
        assert!((p.list_usd - (1.4 + 4.4)).abs() < 1e-9);
        assert!((p.allowance_usd - p.list_usd / 20.0).abs() < 1e-9);
    }

    #[test]
    fn price_cache_write_and_reasoning() {
        let m = model("deepseek/deepseek-v4.1-flash").unwrap();
        let t = Tokens {
            input: 0,
            output: 1_000_000,
            reasoning: 1_000_000,
            cache_read: 0,
            cache_write: Some(1_000_000),
        };
        let p = price(&t, m, "token-pass").unwrap();
        // reasoning 1M * 0.6 + output 1M *0.6 + cache_write 1M *0.15
        let expected = 0.6 + 0.6 + 0.15;
        assert!((p.list_usd - expected).abs() < 1e-9, "{}", p.list_usd);
    }

    #[test]
    fn price_cache_read() {
        let m = model("amazon/ergo-1.0").unwrap();
        let t = Tokens {
            input: 0,
            output: 0,
            reasoning: 0,
            cache_read: 1_000_000,
            cache_write: None,
        };
        let p = price(&t, m, "token-pass").unwrap();
        assert!((p.list_usd - 0.03).abs() < 1e-9);
    }

    #[test]
    fn equivalent_list() {
        let p = plan("token-pass").unwrap();
        let m = model("zai/glm-5.3").unwrap();
        assert_eq!(equivalent_list_usd(p, m), Some(100.0));
        let m2 = model("deepseek/deepseek-v4.1-flash").unwrap();
        assert_eq!(equivalent_list_usd(p, m2), Some(50.0));
        let m3 = model("zai/glm-5.4").unwrap();
        assert_eq!(equivalent_list_usd(p, m3), Some(75.0));
        let m4 = model("moonshotai/kimi-k3").unwrap();
        assert_eq!(equivalent_list_usd(p, m4), Some(25.0));
        let p2 = plan("token-pass-plus").unwrap();
        assert_eq!(equivalent_list_usd(p2, m2), Some(100.0));
        assert_eq!(equivalent_list_usd(p2, m3), Some(150.0));
    }

    #[test]
    fn infer_plan_rules() {
        assert_eq!(infer_plan(None, true), "token-pass");
        assert_eq!(infer_plan(Some(20.0), false), "token-pass-plus");
        assert_eq!(infer_plan(Some(5.0), false), "token-pass");
        assert_eq!(infer_plan(None, false), "token-pass");
    }

    #[test]
    fn zero_tokens_price_zero() {
        let m = model("moonshotai/kimi-k3").unwrap();
        let p = price(&Tokens::default(), m, "token-pass").unwrap();
        assert_eq!(p.list_usd, 0.0);
        assert_eq!(p.allowance_usd, 0.0);
    }
}
