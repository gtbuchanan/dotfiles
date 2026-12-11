//! Runs the built pane-session as Claude Code's hooks and `ccr` do, against a
//! sandboxed home. The pane comes from `TMUX_PANE` and its server from the
//! socket in `TMUX`, as tmux and psmux both export them into the pane.

mod forgetting;
mod pruning;
mod recording;
mod resolving;
#[cfg(unix)]
mod snapshot;
mod support;

use std::process::Command;
use support::fixture;

#[test]
fn rejects_an_unknown_agent() {
    let sandbox = fixture();

    let output = sandbox
        .output(Command::new(env!("CARGO_BIN_EXE_pane-session")).args(["codex", "--resolve"]));

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn rejects_an_unknown_argument() {
    let sandbox = fixture();

    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_pane-session")).args([
        "claude",
        "--resolve",
        "--frobnicate",
    ]));

    assert_eq!(output.status.code(), Some(2));
}
