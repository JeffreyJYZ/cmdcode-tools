// argv handling the shared parser cannot do on its own: `vuse model <id>` takes
// a positional, and a few vuse-only flags are lifted out of argv first — the
// same seam `ocuse::cli` and `oduse::args` use.
//
// The shared parser (`crate::cli`) is cmduse's first, so anything cmduse has no
// use for is removed here rather than taught to that parser.
use crate::cli;
use crate::report_render::Fmt;
use crate::vuse::status::Source;
use std::ffi::OsString;

/// The tier ids `core/vuse.json` declares. `--plan` accepts nothing else: a
/// typo would otherwise silently measure against the default.
pub const TIERS: &[&str] = &["token-pass", "token-pass-plus"];

/// The tier used when `--plan` is absent. Essential is the plan the meter's own
/// `specCode` answers on this account, so a missing flag cannot pick a quota
/// four times the real one.
pub const DEFAULT_TIER: &str = "token-pass";

/// Flags whose value is the next argv token (mirrors the shared parser). Used
/// only to locate the `model <id>` positional before parsing.
const VALUE_FLAGS: &[&str] = &[
    "-i",
    "--interval",
    "-w",
    "--bar-width",
    "-b",
    "--bursts",
    "--days",
    "--last",
    "-l",
    "--since",
    "--hours",
    "--tz",
    "--db",
    "--plan",
    "--window",
    "--period-start",
    "--rows",
    "--cache",
];

/// `vuse model <id>` takes a plain positional, which the shared parser (written
/// for cmduse, whose `model` takes none) rejects. Pull the id out first so the
/// rest of argv parses exactly as the shared parser expects.
pub fn split_model_id(argv: Vec<OsString>) -> (Vec<OsString>, Option<String>) {
    let strs: Vec<String> = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut drop_at = None;
    let mut skip_value = false;
    let mut after_model = false;
    for (i, tok) in strs.iter().enumerate() {
        if skip_value {
            skip_value = false;
            continue;
        }
        if tok.starts_with('-') {
            // `--flag=value` carries its own value; only a bare value flag
            // consumes the next token. Splitting on `=` here would eat it.
            if VALUE_FLAGS.contains(&tok.as_str()) {
                skip_value = true;
            }
            continue;
        }
        if after_model {
            drop_at = Some(i);
            break;
        }
        after_model = tok == "model";
    }
    let id = drop_at.map(|i| strs[i].clone());
    let argv = argv
        .into_iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != drop_at)
        .map(|(_, a)| a)
        .collect();
    (argv, id)
}

/// `--cache <dur>` and `--no-cache` are vuse's own (the shared parser has no
/// cache concept). `vuse` has no fetched catalogue to expire — its rates are
/// baked into `core/vuse.json` — so both are accepted for parity with the
/// siblings and change only how the **store** read is memoised within a run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheFlags {
    /// `--no-cache`: recompute every frame instead of reusing the scan.
    pub no_cache: bool,
    /// `--cache <dur>`; `None` keeps the default TTL.
    pub ttl_secs: Option<u64>,
}

/// Drop `--no-cache` and `--cache <dur>` from argv, remembering both. A bare
/// `--cache` or a non-duration value is an error reported before anything runs,
/// never a silent zero.
pub fn lift_cache_flags(argv: Vec<OsString>) -> (Vec<OsString>, CacheFlags, Option<String>) {
    let mut flags = CacheFlags::default();
    let mut error = None;
    let mut kept: Vec<OsString> = Vec::with_capacity(argv.len());
    let mut iter = argv.into_iter();
    while let Some(arg) = iter.next() {
        let text = arg.to_string_lossy().into_owned();
        if text == "--no-cache" {
            flags.no_cache = true;
            continue;
        }
        if text != "--cache" && !text.starts_with("--cache=") {
            kept.push(arg);
            continue;
        }
        let value = match text.strip_prefix("--cache=") {
            Some(value) => value.to_string(),
            None => match iter.next() {
                Some(value) => value.to_string_lossy().into_owned(),
                None => {
                    error = Some("--cache needs a duration (0, 30s, 15m, 6h, 1d)".into());
                    continue;
                }
            },
        };
        match parse_duration(&value) {
            Some(0) => flags.no_cache = true,
            Some(ttl) => flags.ttl_secs = Some(ttl),
            None => {
                error = Some(format!(
                    "--cache expects 0, 30s, 15m, 6h or 1d (got '{value}')"
                ))
            }
        }
    }
    (kept, flags, error)
}

/// `0` / `30s` / `15m` / `6h` / `1d`, or a bare count of seconds. Anything else,
/// including an empty value, is `None` so the caller refuses it.
pub fn parse_duration(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (digits, scale) = match text.chars().last()? {
        's' => (text.get(..text.len() - 1)?, 1u64),
        'm' => (text.get(..text.len() - 1)?, 60),
        'h' => (text.get(..text.len() - 1)?, 3_600),
        'd' => (text.get(..text.len() - 1)?, 86_400),
        _ => (text, 1),
    };
    digits.parse::<u64>().ok()?.checked_mul(scale)
}

/// argv -> (what the shared parser sees, the `model` id, the cache flags).
pub fn prepare(argv: Vec<OsString>) -> (Vec<OsString>, Option<String>, CacheFlags, Option<String>) {
    let (argv, flags, error) = lift_cache_flags(argv);
    let (argv, model_id) = split_model_id(argv);
    (argv, model_id, flags, error)
}

/// The tier a run measures against: `--plan`, else the meter's own `specCode`
/// when it named a known tier, else [`DEFAULT_TIER`].
///
/// The server is authoritative when it answers — a user who bought Pro must not
/// see Essential's 45,000-credit denominator because they left the flag off — and
/// the flag only decides when the server said nothing (or named a tier this build
/// does not know).
pub fn tier(args_plan: Option<&str>, meter: Option<&Source>) -> String {
    if let Some(plan) = args_plan {
        return plan.to_string();
    }
    if let Some(meter) = meter.and_then(Source::meter) {
        if meter.window.is_some() {
            return "token-pass".to_string();
        }
        if let Some(g) = meter.granted_usd {
            if g >= 15.0 {
                return "token-pass-plus".to_string();
            }
        }
        return "token-pass".to_string();
    }
    DEFAULT_TIER.to_string()
}

/// Is this a tier id this build can price?
pub fn known_tier(id: &str) -> bool {
    TIERS.contains(&id)
}

/// The live watch loop is the default, but `-1`/`--once` and `--json` both want
/// a single frame printed and an exit. A bare `--json` used to fall into the loop
/// and print nothing on the siblings, so it is one-shot here too.
pub fn wants_watch(args: &cli::Args) -> bool {
    !args.once && !args.json && !args.csv
}

/// cmduse's small-terminal rule: one clipped line instead of the full frame.
pub fn compact_frame(rows: usize, cols: usize) -> bool {
    cols > 0 && (rows < 16 || cols < 40)
}

/// Report output format, mirroring the siblings' (`--json` / `--csv` / table).
pub fn output_fmt(args: &cli::Args) -> Fmt {
    if args.json {
        Fmt::Json
    } else if args.csv {
        Fmt::Csv
    } else {
        Fmt::Table
    }
}

/// Spend-burst state: a CLI `-b/--bursts` turns it on for the run; otherwise it
/// follows the config flag. The cap is the CLI value, else the config sample
/// count, clamped 5–240.
pub fn burst_config(bursts: Option<usize>, enabled: bool, samples: usize) -> (bool, usize) {
    let on = bursts.is_some() || enabled;
    let cap = if on {
        bursts.or(Some(samples)).unwrap_or(40).clamp(5, 240)
    } else {
        0
    };
    (on, cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_model_id_is_pulled_out_before_parsing() {
        let (rest, id, _, _) = prepare(argv(&["vuse", "model", "unknown-model"]));
        assert_eq!(id.as_deref(), Some("unknown-model"));
        let rest: Vec<String> = rest.iter().map(|a| a.to_string_lossy().into()).collect();
        assert_eq!(rest, vec!["vuse", "model"]);

        // No id at all is not an error: `model` alone prints the table.
        let (_, id, _, _) = prepare(argv(&["vuse", "model"]));
        assert!(id.is_none());

        // A value flag's argument is skipped, not mistaken for the id.
        let (_, id, _, _) = prepare(argv(&["vuse", "model", "--days", "7", "glm-5.3"]));
        assert_eq!(id.as_deref(), Some("glm-5.3"));

        // Attached values never consume the next token.
        let (_, id, _, _) = prepare(argv(&["vuse", "model", "--days=7", "glm-5.3"]));
        assert_eq!(id.as_deref(), Some("glm-5.3"));

        // Another command's positional-free args are untouched.
        let (_, id, _, _) = prepare(argv(&["vuse", "daily", "--days", "7"]));
        assert!(id.is_none());
    }

    #[test]
    fn cache_flags_are_lifted_and_a_bad_value_is_refused() {
        let (rest, flags, error) = lift_cache_flags(argv(&["vuse", "-1", "--cache", "15m"]));
        assert_eq!(error, None);
        assert_eq!(flags.ttl_secs, Some(900));
        let rest: Vec<String> = rest.iter().map(|a| a.to_string_lossy().into()).collect();
        assert_eq!(rest, vec!["vuse", "-1"]);

        // `--no-cache` is the same switch as `--cache 0`, in one token.
        let (_, flags, error) = lift_cache_flags(argv(&["vuse", "--no-cache"]));
        assert_eq!(error, None);
        assert!(flags.no_cache);
        let (_, flags, error) = lift_cache_flags(argv(&["vuse", "--cache", "0"]));
        assert_eq!(error, None);
        assert!(flags.no_cache);

        // The attached form parses too.
        let (_, flags, _) = lift_cache_flags(argv(&["vuse", "--cache=2h"]));
        assert_eq!(flags.ttl_secs, Some(7_200));

        // A word, or no value at all, is refused before anything runs.
        assert!(lift_cache_flags(argv(&["vuse", "--cache", "soon"]))
            .2
            .is_some());
        assert!(lift_cache_flags(argv(&["vuse", "--cache"])).2.is_some());
    }

    #[test]
    fn durations_take_a_unit_and_anything_else_is_none() {
        for (text, want) in [
            ("0", Some(0)),
            ("45", Some(45)),
            ("30s", Some(30)),
            ("15m", Some(900)),
            ("6h", Some(21_600)),
            ("1d", Some(86_400)),
            ("", None),
            ("soon", None),
            ("6w", None),
        ] {
            assert_eq!(parse_duration(text), want, "{text}");
        }
    }

    #[test]
    fn the_tier_comes_from_the_flag_then_the_server_then_the_default() {
        // An explicit flag always wins: the user asked to measure against it.
        assert_eq!(tier(Some("token-pass-plus"), None), "token-pass-plus");
        // With no flag, the server's own specCode is authoritative.
        let meter = crate::vuse::status::Meter {
            tier: "token-pass-plus".into(),
            tier_name: "Token Pass Plus".into(),
            status: "active".into(),
            used_pct: 1.0,
            remaining_pct: 99.0,
            reset_at: None,
            resets_at_iso: None,
            period_start: None,
            period_end: None,
            windows: Vec::new(),
            granted_usd: Some(20.0),
            remaining_usd: Some(19.8),
            gateway_balance_usd: 0.0,
            total_used_usd: 0.0,
            window: None,
        };
        let source = Source::Http(Box::new(meter));
        assert_eq!(tier(None, Some(&source)), "token-pass-plus");
        // Nothing known: the default, never a guessed quota.
        assert_eq!(tier(None, None), DEFAULT_TIER);
        let unknown = crate::vuse::status::Meter {
            tier: "enterprise-plus".into(),
            ..match Source::Http(Box::new(crate::vuse::status::Meter {
                tier: String::new(),
                tier_name: String::new(),
                status: String::new(),
                used_pct: 0.0,
                remaining_pct: 0.0,
                reset_at: None,
                resets_at_iso: None,
                period_start: None,
                period_end: None,
                windows: Vec::new(),
                granted_usd: None,
                remaining_usd: None,
                gateway_balance_usd: 0.0,
                total_used_usd: 0.0,
                window: None,
            })) {
                Source::Http(m) => *m,
                _ => unreachable!(),
            }
        };
        assert_eq!(
            tier(None, Some(&Source::Http(Box::new(unknown)))),
            DEFAULT_TIER
        );
    }

    #[test]
    fn every_declared_tier_is_known_and_a_near_miss_is_not() {
        for id in TIERS {
            assert!(known_tier(id), "{id}");
        }
        assert!(known_tier(DEFAULT_TIER));
        assert!(!known_tier("pro-plus"));
        assert!(!known_tier("Essential"), "ids are lowercase");
        assert!(!known_tier(""));
    }

    #[test]
    fn json_and_csv_leave_the_watch_loop() {
        let parse = |args: &[&str]| {
            crate::cli::parse_args_from(
                std::iter::once(OsString::from("vuse")).chain(args.iter().map(OsString::from)),
                crate::cli::Binary::Vuse,
            )
            .expect("parses")
        };
        assert!(wants_watch(&parse(&[])));
        assert!(!wants_watch(&parse(&["-1"])));
        assert!(!wants_watch(&parse(&["--once"])));
        assert!(!wants_watch(&parse(&["--json"])));
        // A CSV report must not paint a frame either.
        assert!(!wants_watch(&parse(&["--csv"])));
    }

    #[test]
    fn the_compact_frame_switches_on_a_small_terminal() {
        assert!(!compact_frame(40, 120));
        assert!(compact_frame(10, 120));
        assert!(compact_frame(40, 30));
        assert!(!compact_frame(0, 0), "unknown size never compacts");
    }

    #[test]
    fn the_format_maps_the_flags() {
        let parse = |args: &[&str]| {
            crate::cli::parse_args_from(
                std::iter::once(OsString::from("vuse")).chain(args.iter().map(OsString::from)),
                crate::cli::Binary::Vuse,
            )
            .expect("parses")
        };
        assert!(matches!(output_fmt(&parse(&[])), Fmt::Table));
        assert!(matches!(output_fmt(&parse(&["--json"])), Fmt::Json));
        assert!(matches!(output_fmt(&parse(&["--csv"])), Fmt::Csv));
    }

    #[test]
    fn vuse_accepts_the_family_flags_and_refuses_the_two_it_cannot_honour() {
        for args in [
            vec!["-1"],
            vec!["--json"],
            vec!["--csv"],
            vec!["--tz", "+05:30"],
            vec!["--days", "7"],
            vec!["--hours", "6"],
            vec!["--since", "2026-01-01T00:00:00Z"],
            vec!["--rows", "5"],
            vec!["--plan", "token-pass-plus"],
            vec!["--no-api"],
            vec!["--window", "all"],
            vec!["--period-start", "2026-12-01"],
            vec!["--db", "/tmp/x.db"],
            vec!["--gated"],
            vec!["--verbose"],
            vec!["--dismiss-update"],
            vec!["config", "set", "interval=10"],
        ] {
            assert!(
                crate::cli::parse_args_from(
                    std::iter::once(OsString::from("vuse")).chain(args.iter().map(OsString::from)),
                    crate::cli::Binary::Vuse,
                )
                .is_ok(),
                "vuse must accept {args:?}"
            );
        }
        // `--profile` needs an arkcli profile and `--infer-anniversary` needs a
        // local period start to infer: this plan has neither, so both are
        // refused rather than silently ignored.
        for flag in [vec!["--profile", "x"], vec!["--infer-anniversary"]] {
            assert!(
                crate::cli::parse_args_from(
                    std::iter::once(OsString::from("vuse")).chain(flag.iter().map(OsString::from)),
                    crate::cli::Binary::Vuse,
                )
                .is_err(),
                "vuse must refuse {flag:?}"
            );
        }
    }
}
