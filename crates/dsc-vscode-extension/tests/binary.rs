//! Runs the built `dsc-vscode-extension` against a stub `code` on PATH: what
//! the binary wires together, while the library's tests drive each decision
//! through a fake `code`.

use gtbuchanan_test_utils::Sandbox;
use std::ffi::OsStr;
use std::process::{Command, Output};

const WANTED: &str = r#"{"extensions":["a.a"]}"#;

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    run_on(sandbox, operation, instance, &sandbox.path_with("bin"))
}

/// Runs `operation` on `instance` with PATH as `path`.
fn run_on(sandbox: &Sandbox, operation: &str, instance: &str, path: &OsStr) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-vscode-extension"));
    command
        .args([operation, "--input", instance])
        .env("PATH", path);
    sandbox.output(&mut command)
}

/// A sandbox whose `bin/code` lists `listing` and succeeds at anything else.
fn listing(listing: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/code", "");
    sandbox.answer_when("bin/code", &["--list-extensions"], listing);
    sandbox
}

#[test]
fn tests_a_listed_extension_as_in_state() {
    let sandbox = listing("A.a\n");

    let output = run(&sandbox, "test", WANTED);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn reports_the_listing_failing() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/code", 1);

    let output = run(&sandbox, "get", WANTED);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-vscode-extension: code --list-extensions failed: "),
        "{stderr}"
    );
}

#[test]
fn asks_code_to_install_a_missing_extension() {
    let sandbox = listing("");
    sandbox.fail_when("bin/code", &["--install-extension", "a.a"], 1);

    let output = run(&sandbox, "set", WANTED);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-vscode-extension: code --install-extension a.a failed: "),
        "{stderr}"
    );
}

#[test]
fn reports_an_extension_code_leaves_missing() {
    let sandbox = listing("");

    let output = run(&sandbox, "set", WANTED);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-vscode-extension: code left a.a uninstalled"),
        "{stderr}"
    );
}

/* PATH holds only the sandbox's empty `bin`, so no VS Code the host has
 * installed serves. Windows falls back to the registry's PATH, which may
 * hold one. */
#[cfg(not(windows))]
mod without_code {
    use super::{WANTED, run_on};
    use gtbuchanan_test_utils::Sandbox;
    use std::process::Output;

    fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
        run_on(
            sandbox,
            operation,
            instance,
            sandbox.root().join("bin").as_os_str(),
        )
    }

    #[test]
    fn refuses_wanted_extensions() {
        let sandbox = Sandbox::new();

        let output = run(&sandbox, "get", WANTED);

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.lines().last(),
            Some("dsc-vscode-extension: couldn't find code on PATH"),
            "{stderr}"
        );
    }

    #[test]
    fn tests_absent_extensions_as_in_state() {
        let sandbox = Sandbox::new();

        let output = run(&sandbox, "test", r#"{"extensions":["a.a"],"_exist":false}"#);

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
    }
}

#[test]
fn reports_an_install_to_dsc_as_progress() {
    let sandbox = listing("");

    let output = run(&sandbox, "set", WANTED);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": "dsc-vscode-extension: installing a.a" })
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-vscode-extension")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
