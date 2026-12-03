// oduse — OpenDesign usage, same CLI shape as cmduse/ocuse/arkuse.
//
// Data: the Open Design desktop app's own SQLite store (read-only) for per-turn
// tokens; the account's real 5-hour / 7-day window meters from the bundled
// `vela` CLI (`billing preflight`, no cookie) or the console's `billing/snapshot`
// (a user-supplied cookie); and a wallet balance from the account API or the
// app's local daemon.
//
// The front-end is shared: `cmduse/src/cli.rs` parses argv for all four binaries,
// `config.rs` owns the config files, `notify.rs` the desktop notice,
// `update_check.rs` the crates.io line. oduse supplies its own source and
// renderers, plus the three pieces a fourth source needed: a context, the
// subcommand dispatch, and the dashboard frame.
//
// Lives in the library so `oduse` and its `odusedev` twin share one entry point.
mod ctx;
mod dispatch;
mod frame;

use crate::cli::{self, Binary, SubCmd};
use crate::oduse::api_wallet;
use crate::oduse::args;
use crate::oduse::catalogue;
use crate::oduse::meter;
use crate::oduse::od;
use crate::oduse::opencode;
use crate::oduse::window;
use crate::oduse::{db, period, render};
use ctx::Ctx;

pub fn run() {
    let (argv, session_cookie) = args::split_session_cookie(std::env::args_os().collect());
    let (argv, workspace) = args::split_workspace(argv);
    let (argv, model_id) = args::split_model_id(argv);
    let (argv, catalog_settings) = match args::split_catalog_flags(argv) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    let args = match cli::parse_args_from(argv, Binary::Oduse) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if args.help {
        cli::usage(Binary::Oduse);
        return;
    }
    if let Some(cs) = args.config_set {
        if let Err(e) = crate::config::set(Binary::Oduse, &cs) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.dismiss_update {
        match crate::update_check::latest_newer() {
            Ok(Some(v)) => match crate::config::set_dismissed(Binary::Oduse, &v) {
                Ok(()) => println!("dismissed update notice for {v}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            },
            Ok(None) => println!("oduse is up to date ({})", env!("CARGO_PKG_VERSION")),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let cfg = crate::config::load(Binary::Oduse);
    let colours = !args.plain && crate::render::color_enabled();
    let db_path = args.db.clone().unwrap_or_else(db::default_path);
    // The harness store is the second source and has no shared flag: `--db` is
    // the app's store, so this one is configured by env alone (`OD_OPENCODE_DB`,
    // then opencode's own `$OPENCODE_DB`).
    let opencode_path = opencode::default_path();
    let now = window::now_ms();

    // One catalogue for the whole run: the live price list (disk-cached 6 h)
    // merged over the baked seed, installed so the dashboard, `--json`, the
    // statusline and MCP all read the same table and the same provenance.
    let catalog = od::install(catalogue::resolve(catalog_settings, now / 1000));

    // One width for every one-shot text output, resolved exactly like the watch
    // frame. Machine formats get None and bypass the wrapper altogether.
    let width = crate::one_shot_width(&args);

    // `plans` needs neither the store nor a plan id: the catalogue is static.
    if let Some(SubCmd::Plans) = args.subcmd {
        if args.json {
            print!("{}", render::plans_json());
        } else {
            print!("{}", crate::wrap_text(&render::plans_text(colours), width));
        }
        return;
    }

    // Which plan the caps belong to: told, because the store records no
    // subscription and the wallet reports a balance rather than a tier.
    let plan_id = args
        .plan
        .clone()
        .unwrap_or_else(|| od::DEFAULT_PLAN.to_string());
    let Some(plan) = catalog.plan(&plan_id) else {
        eprintln!(
            "oduse: --plan expects one of {} (got {plan_id})",
            catalog.plan_ids().join(", ")
        );
        std::process::exit(2);
    };

    // `models` is the catalogue: no store read.
    if let Some(SubCmd::Models) = args.subcmd {
        if args.json {
            print!("{}", render::models_json(&plan_id));
        } else {
            print!(
                "{}",
                crate::wrap_text(&render::models_text(&plan_id, colours), width)
            );
        }
        return;
    }

    // `--since` (an ISO-8601 instant) pins the report window, as in cmduse. It
    // yields epoch milliseconds — the same units as the store's `created_at`.
    let since_override = args
        .since
        .as_deref()
        .and_then(cmduse_core::dates::parse_iso_utc)
        .map(|ms| ms as i64);
    let period = match period::resolve(&args, now, since_override) {
        Ok(period) => period,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let api_base = api_wallet::base_url();
    let resolved = meter::resolve(args.no_wallet, session_cookie.as_deref(), &api_base);
    let days: i64 = args.last.unwrap_or(120) as i64;
    let ctx = Ctx {
        args: &args,
        cfg: &cfg,
        catalog: &catalog,
        plan,
        plan_id: &plan_id,
        db_path: &db_path,
        opencode_path: &opencode_path,
        model_id: model_id.as_deref(),
        days,
        hours: args.hours.unwrap_or(24) as i64,
        now,
        tz_secs: args.tz.unwrap_or(0),
        colours,
        fmt: args::output_fmt(&args),
        width,
        period: &period,
        wallet: resolved.wallet,
        wallet_error: resolved.error,
        wallet_source: resolved.source,
        session_cookie,
        workspace,
        no_api: args.no_api,
        api_base,
        report_window: period::read_since(now, &period, args.last.map(|d| d as i64)),
    };
    if dispatch::subcommand(&ctx) {
        return;
    }
    frame::dashboard(&ctx);
}
