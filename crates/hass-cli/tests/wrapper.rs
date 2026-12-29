//! Runs the built wrapper on the one path that never reaches the vault:
//! hass-cli isn't installed. Every other run resolves the credential from the
//! real store, so the environment it builds is tested in the library instead.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/* Termux finds mise's shim under HOME. */
#[cfg(unix)]
fn run_without_hass_cli(sandbox: &Sandbox) -> Output {
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_hass-cli"))
            .arg("state")
            .env("HOME", sandbox.root().join("home")),
    )
}

/* Windows asks mise where hass-cli is installed, so a mise that knows of no
 * hass-cli stands in for one never installed. */
#[cfg(windows)]
fn run_without_hass_cli(sandbox: &Sandbox) -> Output {
    let _ = sandbox.failing_stub("bin/mise", 1);
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_hass-cli"))
            .arg("state")
            .env("PATH", sandbox.path_with("bin")),
    )
}

#[test]
fn exits_127_when_hass_cli_is_not_installed() {
    let sandbox = Sandbox::new();

    let output = run_without_hass_cli(&sandbox);

    assert_eq!(output.status.code(), Some(127));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mise install"),
        "{output:?}"
    );
}

/* The run that reached mise asked it for hass-cli's installed path. */
#[cfg(windows)]
#[test]
fn asks_mise_where_hass_cli_is_installed() {
    let sandbox = Sandbox::new();

    let _ = run_without_hass_cli(&sandbox);

    assert_eq!(
        sandbox.recorded_args("bin/mise"),
        Some(vec!["which".into(), "hass-cli".into()])
    );
}
