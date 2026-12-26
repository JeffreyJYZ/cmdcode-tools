use cmduse_core::vuse;

fn doc() -> serde_json::Value {
    serde_json::from_str(cmduse_core::vuse::VUSE_JSON).expect("core/vuse.json parses")
}

#[test]
fn every_plan_in_the_json_matches_the_rust_table() {
    let v = doc();
    let json_plans = v["plans"].as_array().expect("plans array");
    assert_eq!(json_plans.len(), vuse::plans().len());
    for (row, plan) in json_plans.iter().zip(vuse::plans()) {
        assert_eq!(row["id"].as_str().unwrap(), plan.id);
        assert_eq!(row["name"].as_str().unwrap(), plan.name);
        assert_eq!(row["priceUsd"].as_f64().unwrap(), plan.price_usd);
        assert_eq!(row["grantedUsd"].as_f64().unwrap(), plan.granted_usd);
        assert_eq!(row["fiveHourFraction"].as_f64(), plan.five_hour_fraction);
        assert_eq!(vuse::plan(plan.id), Some(plan));
    }
}

#[test]
fn every_model_in_the_json_matches_the_rust_table() {
    let v = doc();
    let json_models = v["models"].as_array().expect("models array");
    assert_eq!(json_models.len(), vuse::models().len());
    for (row, rate) in json_models.iter().zip(vuse::models()) {
        assert_eq!(row["id"].as_str().unwrap(), rate.id);
        assert_eq!(row["name"].as_str().unwrap(), rate.name);
        assert_eq!(row["inputUSDPerM"].as_f64().unwrap(), rate.input_usd_per_m);
        assert_eq!(
            row["cacheReadUSDPerM"].as_f64().unwrap(),
            rate.cache_read_usd_per_m
        );
        assert_eq!(
            row["outputUSDPerM"].as_f64().unwrap(),
            rate.output_usd_per_m
        );
        assert_eq!(
            row["multiplierTokenPass"].as_f64().unwrap(),
            rate.multiplier_token_pass
        );
        assert_eq!(
            row["multiplierTokenPassPlus"].as_f64().unwrap(),
            rate.multiplier_token_pass_plus
        );
        assert_eq!(vuse::model(rate.id), Some(rate));
    }
}

#[test]
fn all_nine_model_ids_present() {
    let ids: Vec<&str> = vuse::models().iter().map(|m| m.id).collect();
    for id in [
        "moonshotai/kimi-k3",
        "moonshotai/kimi-k3.1-pro",
        "zai/glm-5.3",
        "zai/glm-5.3-flash",
        "zai/glm-5.4",
        "deepseek/deepseek-v4.1-flash",
        "deepseek/deepseek-v4.1-flash-1017",
        "deepseek/deepseek-v4.1-flash-1214",
        "amazon/ergo-1.0",
    ] {
        assert!(ids.contains(&id), "missing model {id}");
    }
    assert_eq!(ids.len(), 9);
}

#[test]
fn multipliers_match() {
    let m = vuse::model("zai/glm-5.3").unwrap();
    assert_eq!(m.multiplier_token_pass, 20.0);
    assert_eq!(m.multiplier_token_pass_plus, 10.0);
    let m2 = vuse::model("deepseek/deepseek-v4.1-flash").unwrap();
    assert_eq!(m2.multiplier_token_pass, 10.0);
    assert_eq!(m2.multiplier_token_pass_plus, 5.0);
}

#[test]
fn equivalent_full_month_coverage() {
    let tp = vuse::plan("token-pass").unwrap();
    let plus = vuse::plan("token-pass-plus").unwrap();
    // Token Pass
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("zai/glm-5.3").unwrap()),
        Some(100.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("deepseek/deepseek-v4.1-flash").unwrap()),
        Some(50.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("zai/glm-5.4").unwrap()),
        Some(75.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("moonshotai/kimi-k3").unwrap()),
        Some(25.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("zai/glm-5.3-flash").unwrap()),
        Some(25.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(tp, vuse::model("amazon/ergo-1.0").unwrap()),
        Some(25.0)
    );
    // Plus
    assert_eq!(
        vuse::equivalent_list_usd(plus, vuse::model("deepseek/deepseek-v4.1-flash").unwrap()),
        Some(100.0)
    );
    assert_eq!(
        vuse::equivalent_list_usd(plus, vuse::model("zai/glm-5.4").unwrap()),
        Some(150.0)
    );
}

#[test]
fn price_examples() {
    use vuse::Tokens;
    let m = vuse::model("zai/glm-5.3").unwrap();
    let t = Tokens {
        input: 1_000_000,
        output: 1_000_000,
        reasoning: 0,
        cache_read: 0,
        cache_write: None,
    };
    let p = vuse::price(&t, m, "token-pass").unwrap();
    assert!((p.list_usd - 5.8).abs() < 1e-9);
    assert!((p.allowance_usd - 5.8 / 20.0).abs() < 1e-9);

    // cache write + reasoning
    let m2 = vuse::model("deepseek/deepseek-v4.1-flash").unwrap();
    let t2 = Tokens {
        input: 0,
        output: 1_000_000,
        reasoning: 1_000_000,
        cache_read: 0,
        cache_write: Some(1_000_000),
    };
    let p2 = vuse::price(&t2, m2, "token-pass").unwrap();
    let expected = 0.6 + 0.6 + 0.15;
    assert!((p2.list_usd - expected).abs() < 1e-9);

    // cache read
    let m3 = vuse::model("amazon/ergo-1.0").unwrap();
    let t3 = Tokens {
        input: 0,
        output: 0,
        reasoning: 0,
        cache_read: 1_000_000,
        cache_write: None,
    };
    let p3 = vuse::price(&t3, m3, "token-pass").unwrap();
    assert!((p3.list_usd - 0.03).abs() < 1e-9);

    // zero
    let p4 = vuse::price(&Tokens::default(), m, "token-pass").unwrap();
    assert_eq!(p4.list_usd, 0.0);
    assert_eq!(p4.allowance_usd, 0.0);

    // unknown plan
    assert!(vuse::price(&Tokens::default(), m, "nope").is_none());
}

#[test]
fn infer_plan_rules() {
    assert_eq!(vuse::infer_plan(None, true), "token-pass");
    assert_eq!(vuse::infer_plan(Some(20.0), false), "token-pass-plus");
    assert_eq!(vuse::infer_plan(Some(5.0), false), "token-pass");
    assert_eq!(vuse::infer_plan(None, false), "token-pass");
}
