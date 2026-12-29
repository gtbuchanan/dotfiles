//! Runs the built `dsc-termux-package` against stub `dpkg-query` and `pkg` on
//! PATH: what the binary wires together, while the library's tests drive
//! each decision through a fake dpkg and pkg.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const INSTANCE: &str = r#"{"packages":["proot"]}"#;

/// A sandbox whose `bin/dpkg-query` prints `answer`.
fn answering(answer: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/dpkg-query", answer);
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-termux-package"));
    command
        .args([operation, "--input", INSTANCE])
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

#[test]
fn tests_an_installed_package_as_in_state() {
    let sandbox = answering("proot\tii \n");

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn asks_pkg_to_install_a_missing_package() {
    let sandbox = answering("");
    let _ = sandbox.answering_stub("bin/pkg", "");

    let _ = run(&sandbox, "set");

    assert_eq!(
        sandbox.recorded_args("bin/pkg"),
        Some(vec![
            "install".to_owned(),
            "-y".to_owned(),
            "proot".to_owned()
        ])
    );
}

#[test]
fn reports_pkg_failing() {
    let sandbox = answering("");
    let _ = sandbox.failing_stub("bin/pkg", 1);

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-termux-package: pkg install -y proot failed: "),
        "{stderr}"
    );
}

#[test]
fn reports_the_install_to_dsc_as_progress() {
    let sandbox = answering("");
    let _ = sandbox.answering_stub("bin/pkg", "");

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": "dsc-termux-package: installing proot" })
    );
}

#[test]
fn reports_no_dpkg_query_to_run() {
    let sandbox = Sandbox::new();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-termux-package"));
    command
        .args(["get", "--input", INSTANCE])
        .env("PATH", sandbox.root().join("bin"));

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-termux-package: couldn't run dpkg-query: "),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-termux-package")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
