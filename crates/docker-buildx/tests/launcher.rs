//! Runs the built launcher against a sandboxed home whose buildx is a stub
//! recording its arguments and the CA bundle it was handed.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::Command;

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "home/.local/share/buildx/buildx",
        r#"printf '%s\n' "${SSL_CERT_FILE-<unset>}" >"$SANDBOX/buildx.cert"
exit "${STUB_BUILDX_EXIT:-0}"
"#,
    );
    sandbox
}

fn buildx(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_docker-buildx"));
    command
        .args(args)
        .env_remove("SSL_CERT_FILE")
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"));
    command
}

#[test]
fn runs_buildx_with_the_arguments() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut buildx(
        &sandbox,
        &["imagetools", "inspect", "node:24 trixie"],
    ));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/buildx/buildx"),
        Some(vec![
            "imagetools".into(),
            "inspect".into(),
            "node:24 trixie".into()
        ])
    );
}

#[test]
fn names_termuxs_ca_bundle() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut buildx(&sandbox, &["version"]));

    assert_eq!(
        sandbox.read("buildx.cert"),
        Some(format!(
            "{}\n",
            sandbox.root().join("prefix/etc/tls/cert.pem").display()
        ))
    );
}

#[test]
fn keeps_a_ca_bundle_the_caller_named() {
    let sandbox = fixture();

    let _ = sandbox.output(buildx(&sandbox, &["version"]).env("SSL_CERT_FILE", "/custom/ca.pem"));

    assert_eq!(
        sandbox.read("buildx.cert").as_deref(),
        Some("/custom/ca.pem\n")
    );
}

#[test]
fn exits_with_its_status() {
    let sandbox = fixture();

    let output = sandbox.output(buildx(&sandbox, &["version"]).env("STUB_BUILDX_EXIT", "3"));

    assert_eq!(output.status.code(), Some(3));
}
