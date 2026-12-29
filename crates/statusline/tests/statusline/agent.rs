//! The agent subcommand, and a payload that isn't one.

use crate::support::{CAP, run, visible};
use gtbuchanan_test_utils::Sandbox;
use std::process::Command;

/// The statusline run with `args` alone, and an empty stdin.
fn bare(sandbox: &Sandbox, args: &[&str]) -> std::process::Output {
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_statusline"))
            .args(args)
            .env("TMPDIR", sandbox.root()),
    )
}

#[test]
fn requires_the_agent_whose_payload_it_reads() {
    let sandbox = Sandbox::new();

    let output = bare(&sandbox, &[]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn rejects_an_agent_it_has_no_adapter_for() {
    let sandbox = Sandbox::new();

    let output = bare(&sandbox, &["gemini"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn names_the_agents_it_knows_when_given_none() {
    let sandbox = Sandbox::new();

    let output = bare(&sandbox, &[]);

    assert!(String::from_utf8_lossy(&output.stderr).contains("claude"));
}

// A payload that isn't JSON still renders a bar rather than nothing.
#[test]
fn a_malformed_payload_still_renders_a_bar() {
    let sandbox = Sandbox::new();
    let dir = sandbox.root().join("plain");
    std::fs::create_dir_all(&dir).unwrap();

    let line = visible(&run(&sandbox, &dir, "not json", &[]).0);

    assert!(line.ends_with(&format!("0% {CAP}\n")), "{line}");
}
