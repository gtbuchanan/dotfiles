//! Runs the built `dsc-github-release-asset` on operations that never reach
//! GitHub, with its install directory in a sandbox: what the binary wires
//! together, while the library's tests drive each decision through a fake
//! GitHub.

use dotfiles_test_utils::Sandbox;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The record of an install from an immutable release of 1.0.0, which no
/// operation asks GitHub about.
const SETTLED: &str = r#"{"digest":"aa","tag":"1.0.0","immutable":true}"#;

/// An instance installing into `path`, with `extra` properties.
fn instance(path: &Path, extra: &serde_json::Value) -> String {
    let mut instance = serde_json::json!({
        "repo": "owner/tool",
        "tag": "1.0.0",
        "asset": "tool.tar.gz",
        "path": path,
    });
    if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
        instance.extend(extra.clone());
    }
    instance.to_string()
}

/// A sandbox holding an install whose record is `SETTLED`.
fn installed() -> Sandbox {
    let sandbox = Sandbox::new();
    let path = sandbox.root().join("tool");
    fs::create_dir_all(&path).expect("the install directory");
    fs::write(path.join(".github-release-asset"), SETTLED).expect("the record");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset"));
    command.args([operation, "--input", instance]);
    sandbox.output(&mut command)
}

#[test]
fn gets_a_missing_install_as_absent() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "get",
        &instance(&sandbox.root().join("tool"), &serde_json::json!({})),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_exist":false"#), "{stdout}");
}

#[test]
fn tests_an_install_of_an_immutable_release_as_in_state() {
    let sandbox = installed();

    let output = run(
        &sandbox,
        "test",
        &instance(&sandbox.root().join("tool"), &serde_json::json!({})),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn removes_an_unwanted_install() {
    let sandbox = installed();

    let _ = run(
        &sandbox,
        "set",
        &instance(
            &sandbox.root().join("tool"),
            &serde_json::json!({"_exist": false}),
        ),
    );

    assert!(!sandbox.exists("tool"));
}

#[test]
fn fails_on_a_check_every_that_isnt_a_duration() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "test",
        &instance(
            &sandbox.root().join("tool"),
            &serde_json::json!({"checkEvery": "daily"}),
        ),
    );

    assert!(!output.status.success());
}
