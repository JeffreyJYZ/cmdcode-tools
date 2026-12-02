// Running the Vela CLI for its two billing answers, and reading what it prints.
//
// Split from `api_vela`'s wire types so a change to the fields cannot touch the
// call sequence, and a change to the call sequence cannot touch the fields.
// Finding and spawning the binary is `vela_run`; this module owns which
// subcommands to ask and how to parse each answer.
//
// The workspace id is **resolved by the caller** (`meter_resolve`), never here:
// `vela billing preflight` refuses to run without one, so this module takes the
// id as a required argument and a caller with none fails before spawning.
use super::api_vela::{
    parse, parse_summary, Meter, Summary, Unavailable, SUMMARY_TIMEOUT_MS, TIMEOUT_MS,
};
use super::meter_resolve::Workspace;
use super::vela_run::{run, run_with_workspace};

/// Ask the control plane for one workspace's windows. The id is required: an
/// absent one is a named failure, never a call the CLI will reject.
pub fn fetch(workspace: &Workspace, _store_path: Option<&str>) -> Result<Meter, Unavailable> {
    let raw = run_with_workspace(
        &[
            "billing",
            "preflight",
            "--workspace-id",
            &workspace.id,
            "--format",
            "json",
        ],
        TIMEOUT_MS,
        Some(&workspace.id),
    )?;
    parse(&raw, Some(&workspace.id))
}

/// The subscription record — tier, period, status. Optional: a preflight alone
/// is a complete meter, so a summary that fails to answer costs the period
/// bounds and nothing else.
pub fn summary() -> Option<Summary> {
    let raw = run(
        &["billing", "summary", "--format", "json"],
        SUMMARY_TIMEOUT_MS,
    )
    .ok()?;
    parse_summary(&raw).ok()
}

/// Last-resort discovery: `vela team-projects list` answers
/// `{"workspaceId":"bojo…","projects":[…]}` for the signed-in account. Only used
/// when neither a flag, the environment nor the app store named one.
pub fn workspace_id() -> Result<String, Unavailable> {
    let raw = run(&["team-projects", "list"], SUMMARY_TIMEOUT_MS)?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| Unavailable::Failed(format!("parse: {e}")))?;
    value
        .get("workspaceId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .ok_or(Unavailable::NoWorkspace)
}
