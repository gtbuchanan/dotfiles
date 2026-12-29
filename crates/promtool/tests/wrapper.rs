//! Runs the built wrapper on the paths that never reach the vault: a home
//! whose mise shim records its arguments. A query would reach the real
//! keystore, so its rewrite, its config and the pipe that carries it are
//! tested in the library instead.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "home/.local/share/mise/shims/promtool",
        r#"exit "${STUB_EXIT:-0}"
"#,
    );
    sandbox
}

fn promtool(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_promtool"));
    command.args(args).env("HOME", sandbox.root().join("home"));
    command
}

#[test]
fn passes_a_local_command_through_untouched() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut promtool(&sandbox, &["check", "rules", "x.yml"]));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/mise/shims/promtool"),
        Some(vec!["check".into(), "rules".into(), "x.yml".into()])
    );
}

#[test]
fn refuses_a_server_without_running_promtool() {
    let sandbox = fixture();

    let output: Output = sandbox.output(&mut promtool(
        &sandbox,
        &["query", "instant", "--server=https://x", "up"],
    ));

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        sandbox.recorded_args("home/.local/share/mise/shims/promtool"),
        None
    );
}

#[test]
fn exits_127_without_the_mise_shim() {
    let sandbox = Sandbox::new();

    let output = sandbox.output(&mut promtool(&sandbox, &["--version"]));

    assert_eq!(output.status.code(), Some(127));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mise install"),
        "{output:?}"
    );
}

#[test]
fn exits_with_the_status_of_promtool() {
    let sandbox = fixture();

    let output = sandbox.output(promtool(&sandbox, &["--version"]).env("STUB_EXIT", "4"));

    assert_eq!(output.status.code(), Some(4));
}
