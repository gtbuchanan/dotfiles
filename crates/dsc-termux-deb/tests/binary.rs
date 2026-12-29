//! Runs the built `dsc-termux-deb` against stub `dpkg-query` and `apt-get` on
//! PATH: what the binary wires together, while the library's tests drive
//! each decision through a fake dpkg and apt.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// An instance pinning `tool` to 1.0.0 from a `.deb` in `sandbox`.
fn instance(sandbox: &Sandbox) -> String {
    serde_json::json!({
        "package": "tool",
        "version": "1.0.0",
        "path": sandbox.root().join("tool.deb"),
    })
    .to_string()
}

/// A sandbox whose `bin/dpkg-query` reports `tool` installed at `version`.
fn installed(version: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/dpkg-query", &format!("{version}\tii \n"));
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-termux-deb"));
    command
        .args([operation, "--input", &instance(sandbox)])
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

#[test]
fn tests_the_pinned_version_installed_as_in_state() {
    let sandbox = installed("1.0.0");

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn tells_apt_get_not_to_ask() {
    let sandbox = installed("0.9.0");
    let _ = sandbox.answering_stub("bin/apt-get", "");
    sandbox.record_env("bin/apt-get", "DEBIAN_FRONTEND");

    let _ = run(&sandbox, "set");

    assert_eq!(
        sandbox
            .recorded_env("bin/apt-get", "DEBIAN_FRONTEND")
            .as_deref(),
        Some("noninteractive")
    );
}

#[test]
fn reports_apt_get_failing() {
    let sandbox = installed("0.9.0");
    let _ = sandbox.failing_stub("bin/apt-get", 1);

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-termux-deb: apt-get update failed: "),
        "{stderr}"
    );
}

#[test]
fn reports_no_dpkg_query_to_run() {
    let sandbox = Sandbox::new();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-termux-deb"));
    command
        .args(["get", "--input", &instance(&sandbox)])
        .env("PATH", sandbox.root().join("bin"));

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-termux-deb: couldn't run dpkg-query: "),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-termux-deb")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
