//! The sandboxed home pane-session runs against, and the helpers that run
//! it as Claude Code's hooks and `ccr` do.

use dotfiles_test_utils::Sandbox;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

pub const SESSION: &str = "11111111-2222-3333-4444-555555555555";
pub const OTHER_SESSION: &str = "bbbbbbbb-0000-0000-0000-000000000000";

/// A sandbox holding a psmux-snapshot stub that writes the arguments it
/// was given. pane-session runs the snapshot through bash, so the stub
/// needs no exec bit, and the suite runs on Windows too.
pub fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let snapshot = sandbox.root().join("home/.psmux/psmux-snapshot");
    std::fs::create_dir_all(snapshot.parent().unwrap()).unwrap();
    std::fs::write(snapshot, r#"printf '%s\n' "$@" >"$SANDBOX/snapshot.args""#).unwrap();
    for dir in ["repo", "other", "panes"] {
        std::fs::create_dir_all(sandbox.root().join(dir)).unwrap();
    }
    sandbox
}

/// Points `command`'s home at the sandbox's. `std::env::home_dir` reads
/// `HOME` on unix and `USERPROFILE` on Windows.
pub fn with_home<'a>(command: &'a mut Command, sandbox: &Sandbox) -> &'a mut Command {
    let home = sandbox.root().join("home");
    command.env("HOME", &home).env("USERPROFILE", &home)
}

/// A socket path of the shape tmux and psmux both put in `$TMUX`:
/// `<socket>,<server pid>,<session id>`.
pub fn socket(server: &str) -> String {
    format!("/tmp/psmux-37668/{server},60648,0")
}

pub fn records(sandbox: &Sandbox) -> PathBuf {
    sandbox.root().join("panes")
}

/// pane-session for `pane` on `server`, run from `dir`, keeping its records
/// in the sandbox's panes directory.
pub fn pane_session(sandbox: &Sandbox, mode: &str, pane: &str, server: &str, dir: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pane-session"));
    command
        .args(["claude", mode, "--root"])
        .arg(records(sandbox))
        .current_dir(sandbox.root().join(dir))
        .env("TMUX_PANE", pane)
        .env("TMUX", socket(server));
    with_home(&mut command, sandbox);
    command
}

pub fn record(sandbox: &Sandbox, pane: &str, session: &str, server: &str) -> Output {
    sandbox.output_with_stdin(
        &mut pane_session(sandbox, "--record", pane, server, "repo"),
        payload(session).as_bytes(),
    )
}

pub fn forget(sandbox: &Sandbox, pane: &str, payload: &str) -> Output {
    sandbox.output_with_stdin(
        &mut pane_session(sandbox, "--forget", pane, "default", "repo"),
        payload.as_bytes(),
    )
}

pub fn resolve(sandbox: &Sandbox, pane: &str, server: &str, dir: &str) -> String {
    let output = sandbox.output(&mut pane_session(sandbox, "--resolve", pane, server, dir));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| entries.flatten().map(|entry| entry.path()).collect(),
    )
}

pub fn record_file(sandbox: &Sandbox, pane: &str) -> PathBuf {
    records(sandbox).join(format!("default-{}.json", pane.replace('%', "_")))
}

pub fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default()).unwrap_or_default()
}

/// The payload a hook hands pane-session for `session`.
pub fn payload(session: &str) -> String {
    format!(r#"{{"session_id":"{session}"}}"#)
}

/// Waits up to two seconds for the snapshot stub to have run, since it runs
/// in the background.
pub fn snapshot_args(sandbox: &Sandbox) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(args) = sandbox.read("snapshot.args") {
            return Some(args);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
