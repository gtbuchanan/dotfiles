//! Runs the built wrapper on the one path that never reaches the vault: a
//! home without hass-cli's mise shim. Every other run resolves the credential
//! from the real keystore, so the environment it builds is tested in the
//! library instead.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::Command;

#[test]
fn exits_127_without_the_mise_shim() {
    let sandbox = Sandbox::new();

    let output = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_hass-cli"))
            .arg("state")
            .env("HOME", sandbox.root().join("home")),
    );

    assert_eq!(output.status.code(), Some(127));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mise install"),
        "{output:?}"
    );
}
