// Which server route answers the window meter, and in what order.
//
// Split from `snapshot` so the wire shape and the selection policy stay
// independent: adding a third route here must not touch the parser, and a wire
// change must not touch the order.
//
// The bundled `vela` CLI comes first because it owns the account credential —
// a signed-in machine needs nothing pasted. The console's `billing/snapshot`
// (a user-supplied cookie) is the fallback, and the local estimate is what
// stands when neither answers.
use crate::oduse::api_wallet::{self, Credential};
use crate::oduse::snapshot::{from_vela, Resolved, Snapshot};

/// The workspace id, and where it came from. The source is carried so a caller
/// can name it when the id turns out not to be readable, and so a test can pin
/// the precedence without reading the environment twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    pub id: String,
}

/// Precedence, and it is deliberate: a flag the user typed beats a value in the
/// environment, which beats what the app happened to store, which beats the CLI's
/// own signed-in workspace. The store comes before the CLI because it costs no
/// process; the CLI is last because it is the one that needs a sign-in.
pub fn workspace(explicit: Option<&str>, store_path: Option<&str>) -> Option<Workspace> {
    if let Some(id) = clean(explicit) {
        return Some(Workspace { id });
    }
    if let Some(id) = std::env::var("OD_WORKSPACE")
        .ok()
        .and_then(|v| clean(Some(&v)))
    {
        return Some(Workspace { id });
    }
    if let Some(id) = store_path.and_then(crate::oduse::db::workspace_from_store) {
        return Some(Workspace { id });
    }
    crate::oduse::vela_fetch::workspace_id()
        .ok()
        .map(|id| Workspace { id })
}

/// The reason a caller should show when no id could be resolved at all. Named
/// once so the frame and `--json` cannot describe the miss differently.
pub const NO_WORKSPACE_REASON: &str =
    "no workspace id: pass --workspace <id>, set OD_WORKSPACE, or open the app once";

fn clean(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// The meter is optional and fails soft. `no_api` is the caller's `--no-api`: a
/// deliberate choice, so no process is spawned and no request is made.
///
/// A missing workspace id is **not** silent: it becomes the resolved error, so
/// the frame says why the estimate is being used instead of quietly falling
/// back. The console cookie route is still tried, because it needs no id (its
/// path is `workspaces/current`).
pub fn resolve(
    explicit_workspace: Option<&str>,
    session_path: Option<&str>,
    api_base: &str,
    no_api: bool,
    store_path: Option<&str>,
) -> Resolved {
    if no_api {
        return Resolved::default();
    }
    let resolved_workspace = workspace(explicit_workspace, store_path);
    let vela = match &resolved_workspace {
        Some(ws) => crate::oduse::vela_fetch::fetch(ws, store_path),
        // No id anywhere: say so rather than asking the CLI for nothing (which
        // is exactly the `--workspace-id is required` failure this avoids).
        None => Err(crate::oduse::api_vela::Unavailable::NoWorkspace),
    };
    let why_vela = match vela {
        Ok(meter) => {
            // The period bounds live only in `billing summary`; one extra local
            // call gives the plan's own month anchor instead of the calendar
            // month this machine assumes. A summary that fails costs only that.
            let summary = crate::oduse::vela_fetch::summary();
            let mut snapshot = from_vela(meter, summary.as_ref());
            snapshot.workspace = resolved_workspace.as_ref().map(|w| w.id.clone());
            // A preflight with no windows answers nothing useful; fall through
            // to the cookie route rather than claiming a meter it does not have.
            if !snapshot.windows.is_empty() {
                return Resolved {
                    snapshot: Some(snapshot),
                    error: None,
                };
            }
            Some("vela answered no windows".to_string())
        }
        Err(why) => Some(why.reason()),
    };
    let credential = api_wallet::credential(session_path);
    if matches!(credential, Credential::Absent) {
        // No cookie and the CLI did not answer: one line names whichever reason
        // the caller can act on, and the local estimate stays.
        return Resolved {
            snapshot: None,
            error: why_vela,
        };
    }
    match crate::oduse::snapshot::fetch(api_base, &credential) {
        Ok(mut snapshot) => {
            snapshot.workspace = resolved_workspace.as_ref().map(|w| w.id.clone());
            Resolved {
                snapshot: Some(snapshot),
                error: None,
            }
        }
        Err(why) => Resolved {
            snapshot: None,
            // Both routes failed: name both, so a dead cookie is not mistaken
            // for the CLI being absent.
            error: Some(join(why_vela.as_deref(), &why.reason())),
        },
    }
}

/// Resolve, holding the last good server answer through a transient failure.
///
/// A child process that times out is not a different measurement, it is a missed
/// sample. Substituting the local estimate for it would swing the frame between
/// two wildly different percentages — 79% weekly from the server, 32% from this
/// store — on every blip, which is the `keepAccount` rule the plugin sidebar
/// already follows. So an error keeps `last` on screen and says the figure is
/// stale; only a run with no previous answer at all falls back to the estimate,
/// and that one names its reason.
pub fn resolve_keeping(
    previous: Option<&Snapshot>,
    explicit_workspace: Option<&str>,
    session_path: Option<&str>,
    api_base: &str,
    no_api: bool,
    store_path: Option<&str>,
) -> Resolved {
    let fresh = resolve(
        explicit_workspace,
        session_path,
        api_base,
        no_api,
        store_path,
    );
    match (fresh.snapshot, fresh.error) {
        // A server answer: use it, and it becomes the new good one.
        (Some(snapshot), _) => Resolved {
            snapshot: Some(snapshot),
            error: None,
        },
        // A missed sample with a good one behind it: keep the number, mark it.
        (None, Some(reason)) => match previous.filter(|s| s.source.is_server()) {
            Some(last) => Resolved {
                snapshot: Some(last.stale(reason.clone())),
                error: Some(reason),
            },
            None => Resolved {
                snapshot: None,
                error: Some(reason),
            },
        },
        (None, None) => Resolved {
            snapshot: previous.cloned(),
            error: None,
        },
    }
}

/// Two reasons on one line, in the order they were tried.
fn join(first: Option<&str>, second: &str) -> String {
    match first {
        Some(first) => format!("{first} · {second}"),
        None => second.to_string(),
    }
}

/// Convenience for the report builder: resolve and return the snapshot alone.
pub fn snapshot_only(
    explicit_workspace: Option<&str>,
    session_path: Option<&str>,
    api_base: &str,
    no_api: bool,
    store_path: Option<&str>,
) -> Option<Snapshot> {
    resolve(
        explicit_workspace,
        session_path,
        api_base,
        no_api,
        store_path,
    )
    .snapshot
}
