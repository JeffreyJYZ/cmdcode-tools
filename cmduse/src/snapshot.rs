use crate::api;
use crate::render::{ModelRow, Snapshot, CYAN, MODEL_ROWS, RESET};
use std::io::Write;

/// `spinner` draws the animated "fetching usage…" line on the controlling
/// terminal while the network fetches run. It is only wanted for the live
/// in-place dashboard: `--once`, `--json`, the MCP `usage` tool and the
/// statusline all render elsewhere, and a spinner written to /dev/tty would
/// paint over whatever program spawned them (e.g. a TUI sidebar). Callers pass
/// `false` there.
pub fn snapshot(spinner: bool, colors: bool) -> Snapshot {
    let mut s = empty_snapshot();

    let key = match api::api_key() {
        Ok(k) => k,
        Err(e) => {
            s.err = Some(format!("no API key ({e}) — run `cmd login`"));
            return s;
        }
    };

    // animated spinner while the (retrying) fetches run, so a slow network
    // doesn't look hung. Written to /dev/tty directly: in watch mode the main
    // thread holds the stdout lock during redraw, and stderr may be redirected.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer = spinner.then(|| {
        let stop = stop.clone();
        let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        std::thread::spawn(move || {
            let mut tty = std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/tty")
                .ok();
            let mut i = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                if let Some(f) = tty.as_mut() {
                    if colors {
                        write!(
                            f,
                            "\r\x1b[2K{CYAN}fetching usage… {}{RESET}",
                            frames[i % frames.len()]
                        )
                        .ok();
                    } else {
                        write!(f, "\r\x1b[2Kfetching usage… {}", frames[i % frames.len()]).ok();
                    }
                    f.flush().ok();
                }
                i += 1;
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        })
    });

    // three endpoints in parallel — slowest one sets the latency
    let (r_sub, r_credits, r_summary) = {
        let k1 = key.clone();
        let k2 = key.clone();
        let t1 = std::thread::spawn(move || api::subscriptions(&k1));
        let t2 = std::thread::spawn(move || api::credits(&k2));
        let t3 = std::thread::spawn(move || api::summary(&key));
        (
            t1.join()
                .unwrap_or_else(|_| Err("subscriptions thread panicked".into())),
            t2.join()
                .unwrap_or_else(|_| Err("credits thread panicked".into())),
            t3.join()
                .unwrap_or_else(|_| Err("summary thread panicked".into())),
        )
    };

    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    if spinner {
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/tty") {
            // erase spinner line; main redraws status line right after
            write!(f, "\r\x1b[2K").ok();
            f.flush().ok();
        }
    }

    let mut errs: Vec<String> = Vec::new();
    match r_sub {
        Ok(v) => {
            warn_unknown_plan(&v.plan_id);
            s.sub = v;
        }
        Err(e) => errs.push(e),
    }
    match r_credits {
        Ok(v) => s.credits = v,
        Err(e) => errs.push(e),
    }
    match r_summary {
        Ok(v) => s.summary = v,
        Err(e) => errs.push(e),
    }
    if !errs.is_empty() {
        s.err = Some(errs.join("; "));
    }

    // Per-model panel. The Account API carries no per-model dimension, so this is
    // the local stores' view — the same rows `cmduse model` prints — and it is
    // therefore a subset of the account totals above. Scoped to the same billing
    // period as the rest of the frame: an all-time table under a period header
    // reads as a bug (it showed a previous month's GLM spend beside this month's
    // totals).
    if s.err.is_none() {
        let since_ms = s
            .sub
            .current_period_start
            .as_deref()
            .and_then(cmduse_core::dates::parse_iso_utc);
        let local = crate::reports::load_local_since(0, since_ms);
        if !local.by_model.is_empty() {
            // Say where it comes from: the account API has no per-model dimension, so
            // this table is this machine's sessions and can be smaller than the totals.
            let block = crate::report_render::model_table(
                &local.by_model,
                crate::report_render::Fmt::Table,
                colors,
                s.sub.current_period_start.as_deref(),
                MODEL_ROWS,
            );
            s.models = Some(block.replacen("By model", "By model (local sessions)", 1));
            // The compact dashboard needs the same rows as structured values so
            // it can print spend, limit and share without parsing a rendered
            // table. Sorting and the row cap are shared with the table above.
            let mut rows: Vec<ModelRow> = local
                .by_model
                .iter()
                .filter(|(_, totals)| totals.usage.cost_usd > 0.0)
                .map(|(id, totals)| ModelRow {
                    id: id.clone(),
                    requests: totals.requests,
                    // Every token class, the same total the reports print: the
                    // displayed token count must not silently drop cache spend.
                    tokens: totals.usage.input_tokens
                        + totals.usage.output_tokens
                        + totals.usage.cache_read_tokens
                        + totals.usage.cache_write_tokens,
                    spend: totals.usage.cost_usd,
                })
                .collect();
            rows.sort_by(|a, b| {
                b.spend
                    .partial_cmp(&a.spend)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.id.cmp(&b.id))
            });
            // Uncapped on purpose: the renderer shows MODEL_ROWS rows and needs
            // every row to print its TOTAL line.
            s.model_rows = rows;
        }
    }

    s
}

/// Warn once per process when the API returns a plan id no NAME_RULE knows:
/// the dashboard would label it "Free" with no monthly cap until plans.json
/// is updated. "free"/empty are real states, not unknowns.
fn warn_unknown_plan(plan_id: &str) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WARNED: AtomicBool = AtomicBool::new(false);
    if plan_id.is_empty() || plan_id == "free" || cmduse_core::plan_rule_matched(plan_id) {
        return;
    }
    if !WARNED.swap(true, Ordering::Relaxed) {
        eprintln!("warning: unknown plan id '{plan_id}' — showing Free; update core/plans.json");
    }
}

fn empty_snapshot() -> Snapshot {
    let now = cmduse_core::dates::now_secs();

    Snapshot {
        sub: api::SubData {
            status: "—".into(),
            plan_id: "free".into(),
            current_period_end: None,
            current_period_start: None,
        },
        credits: api::CreditsResp {
            credits: api::Credits {
                monthly_credits: 0.0,
                purchased_credits: 0.0,
                free_credits: 0.0,
            },
            window_limits: api::WindowLimits {
                five_hour: None,
                weekly: None,
            },
        },
        summary: api::UsageSummary {
            total_count: None,
            total_cost: None,
            success_rate: None,
            total_tokens_in: None,
            total_tokens_out: None,
        },
        now,
        err: None,
        models: None,
        model_rows: Vec::new(),
    }
}
