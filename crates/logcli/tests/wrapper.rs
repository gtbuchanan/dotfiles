//! Runs the built wrapper on the paths that never reach the vault: a home
//! whose mise shim records its arguments and environment, and a Termux prefix
//! for the CA bundle. A query would reach the real keystore, so the plan and
//! the environment it builds are tested in the library instead.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "home/.local/share/mise/shims/logcli",
        r#"printf '%s|%s\n' "${SSL_CERT_FILE-<unset>}" "${LOKI_ADDR-<unset>}" >"$SANDBOX/shim.env"
exit "${STUB_EXIT:-0}"
"#,
    );
    sandbox
}

fn logcli(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logcli"));
    command
        .args(args)
        .env_remove("SSL_CERT_FILE")
        .env_remove("LOKI_ADDR")
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    sandbox.output(command)
}

#[test]
fn runs_the_mise_shim_with_the_arguments_given() {
    let sandbox = fixture();

    run(&sandbox, &mut logcli(&sandbox, &["query", "--help"]));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/mise/shims/logcli"),
        Some(vec!["query".into(), "--help".into()])
    );
}

#[test]
fn points_ssl_cert_file_at_the_termux_bundle() {
    let sandbox = fixture();

    run(&sandbox, &mut logcli(&sandbox, &["--version"]));

    assert_eq!(
        sandbox.read("shim.env"),
        Some(format!(
            "{}/prefix/etc/tls/cert.pem|<unset>\n",
            sandbox.root().display()
        ))
    );
}

#[test]
fn refuses_an_address_without_running_logcli() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        &mut logcli(&sandbox, &["query", "--addr=https://x"]),
    );

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        sandbox.recorded_args("home/.local/share/mise/shims/logcli"),
        None
    );
}

#[test]
fn exits_127_without_the_mise_shim() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, &mut logcli(&sandbox, &["--version"]));

    assert_eq!(output.status.code(), Some(127));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mise install"),
        "{output:?}"
    );
}

#[test]
fn exits_with_the_status_of_logcli() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        logcli(&sandbox, &["--version"]).env("STUB_EXIT", "4"),
    );

    assert_eq!(output.status.code(), Some(4));
}
