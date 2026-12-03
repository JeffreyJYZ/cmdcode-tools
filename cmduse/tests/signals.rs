//! Spawned-binary checks for the interrupt contract: a live reader exits 0 on
//! SIGINT and SIGTERM with nothing on stderr, while a real failure still exits
//! non-zero.
//!
//! Each test spawns the binary `cargo` built for this integration-test target
//! (`CARGO_BIN_EXE_<name>`), so it needs no installed copy. `mcp` mode is the
//! chosen long-lived mode: it needs no terminal, no store and no credentials,
//! it blocks on stdin (so it stays alive exactly like a watch loop does), and
//! it answers a request only after `signals::install()` has run — which makes
//! the reply a readiness handshake rather than a sleep racing a cold start.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

/// A child guaranteed to be killed when the test returns, so a failing
/// assertion never leaves a process behind.
struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Send `sig` to `pid` via `kill(1)`, so the test needs no extra dependency.
fn signal(pid: u32, sig: &str) {
    let status = Command::new("kill")
        .arg(format!("-{sig}"))
        .arg(pid.to_string())
        .status()
        .expect("run kill");
    assert!(status.success(), "kill -{sig} {pid} failed");
}

/// Wait for `child` to exit, up to a generous bound, and return its status.
fn wait_for(child: &mut Child) -> std::process::ExitStatus {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            return status;
        }
        assert!(Instant::now() < deadline, "binary did not exit within 20s");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Spawn `bin` in `mcp` mode and wait for its answer to a `tools/list` call.
///
/// The handler is installed before the server reads its first line, so an
/// answer proves the interrupt contract is armed. Returns the guard, the
/// child's stdin (kept open, which is what keeps it alive) and its stderr.
fn spawn_ready(bin: &str) -> (Guard, ChildStdin) {
    let mut child = Command::new(bin)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn binary");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n")
        .expect("write request");
    stdin.flush().expect("flush request");
    let mut line = String::new();
    stdout.read_line(&mut line).expect("read answer");
    assert!(
        line.contains("jsonrpc"),
        "{bin} gave no MCP answer — the interrupt handler is not armed: {line:?}"
    );
    (Guard(child), stdin)
}

/// Read whatever the child wrote to stderr once it has exited.
fn take_stderr(child: &mut Child) -> String {
    use std::io::Read;
    let mut buf = String::new();
    if let Some(mut err) = child.stderr.take() {
        err.read_to_string(&mut buf).ok();
    }
    buf
}

fn run_interrupt_case(bin: &str, sig: &str) {
    let (mut guard, _stdin) = spawn_ready(bin);
    signal(guard.0.id(), sig);
    let status = wait_for(&mut guard.0);
    let stderr = take_stderr(&mut guard.0);
    assert_eq!(
        status.code(),
        Some(0),
        "{bin} -{sig} must exit 0, got {status:?} (stderr: {stderr:?})"
    );
    assert!(
        stderr.is_empty(),
        "{bin} -{sig} must print nothing on stderr, got {stderr:?}"
    );
}

#[test]
fn cmduse_exits_zero_on_sigint() {
    run_interrupt_case(env!("CARGO_BIN_EXE_cmduse"), "INT");
}

#[test]
fn cmduse_exits_zero_on_sigterm() {
    run_interrupt_case(env!("CARGO_BIN_EXE_cmduse"), "TERM");
}

#[test]
fn ocuse_exits_zero_on_sigint() {
    run_interrupt_case(env!("CARGO_BIN_EXE_ocuse"), "INT");
}

#[test]
fn arkuse_exits_zero_on_sigint() {
    run_interrupt_case(env!("CARGO_BIN_EXE_arkuse"), "INT");
}

#[test]
fn oduse_exits_zero_on_sigint() {
    run_interrupt_case(env!("CARGO_BIN_EXE_oduse"), "INT");
}

#[test]
fn quse_exits_zero_on_sigint() {
    run_interrupt_case(env!("CARGO_BIN_EXE_quse"), "INT");
}

#[test]
fn a_real_failure_still_exits_non_zero() {
    // An unknown flag is a genuine error: the handler must not turn it into 0.
    let out = Command::new(env!("CARGO_BIN_EXE_cmduse"))
        .arg("--definitely-not-a-flag")
        .output()
        .expect("run cmduse");
    assert!(
        !out.status.success(),
        "an unknown flag must fail, got {:?}",
        out.status
    );
    assert_ne!(out.status.code(), Some(0), "error path may never exit 0");
}
