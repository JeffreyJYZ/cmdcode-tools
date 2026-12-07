// The wallet line: the one figure an account or the app itself reports.
//
// It prints beside the windows rather than among them because it is a balance,
// not a window meter — the windows themselves come from `oduse::snapshot` (the
// app's `vela` CLI or the console route). A missing wallet is
// one dim line with the reason (a dead cookie, `daemon not running`, an expired
// control key), never an error and never a zero. The source is stated whenever a
// number exists: two routes can supply one, and they are not interchangeable.
use crate::oduse::window::Report;
use cmduse_core::money;

use super::ink::Ink;

/// The wallet's value and qualifiers, or the reason it is absent: one source
/// for the verbose line and the frame footnote, so the two cannot disagree on
/// what was read. The third field is whether a number was measured at all.
fn wallet_parts(report: &Report) -> Option<(String, String, bool)> {
    match &report.wallet {
        Some(wallet) => {
            let mut bits = vec![money(wallet.balance_usd)];
            if let Some(profile) = &wallet.profile {
                bits.push(profile.clone());
            }
            if let Some(user) = &wallet.user {
                bits.push(user.clone());
            }
            if wallet.stale {
                bits.push("cached".into());
            }
            let mut suffix = String::new();
            if let Some(source) = report.wallet_source {
                suffix.push_str(&format!(" ({})", source.as_str()));
            }
            if let Some(expiry) = &wallet.expires_at {
                // The stamp is ISO-8601; the date is the actionable half on a
                // one-line dashboard. `--json` carries the full value.
                let day = expiry.get(..10).unwrap_or(expiry);
                suffix.push_str(&format!(" · expires {day}"));
            }
            Some((bits.join(" · "), suffix, true))
        }
        None => report
            .wallet_error
            .clone()
            .map(|why| (why, String::new(), false)),
    }
}

pub fn wallet_line(ink: &Ink, report: &Report) -> String {
    match wallet_parts(report) {
        Some((value, suffix, true)) => format!("wallet: {}{suffix}\n", ink.cyan_on(value)),
        Some((reason, _, false)) => format!("{}wallet: {reason}{}\n", ink.dim, ink.reset),
        None => String::new(),
    }
}

/// The same wallet as one plain sentence, for the frame's footnotes (the frame
/// paints them dim itself).
pub fn wallet_note(report: &Report) -> Option<String> {
    wallet_parts(report).map(|(value, suffix, _)| format!("wallet: {value}{suffix}"))
}
