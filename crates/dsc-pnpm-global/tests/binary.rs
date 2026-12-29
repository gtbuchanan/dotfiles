//! Runs the built `dsc-pnpm-global` against a stub pnpm on PATH: what the
//! binary wires together, while the library's tests drive each decision
//! through a fake pnpm.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// What `pnpm ls -g --json` prints with `tool` 1.0.0 installed.
const LISTING: &str = r#"[{"path":"/g","dependencies":{"tool":{"version":"1.0.0"}}}]"#;

/// An instance holding `tool` at 1.0.0, with `extra` properties.
fn instance(extra: &serde_json::Value) -> String {
    let mut instance = serde_json::json!({"packages": [{"name": "tool", "version": "1.0.0"}]});
    if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
        instance.extend(extra.clone());
    }
    instance.to_string()
}

/// A sandbox whose `bin/pnpm` answers every run with `LISTING`.
fn listing() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/pnpm", LISTING);
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-pnpm-global"));
    command
        .args([operation, "--input", instance])
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

#[test]
fn tests_a_package_at_its_pinned_version_as_in_state() {
    let sandbox = listing();

    let output = run(&sandbox, "test", &instance(&serde_json::json!({})));

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn keeps_pnpm_s_output_off_its_own() {
    let sandbox = listing();

    let output = run(&sandbox, "get", &instance(&serde_json::json!({})));

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains(r#""path":"/g""#), "{stdout}");
}

#[test]
fn hands_pnpm_the_instance_s_home() {
    let sandbox = listing();
    sandbox.record_env("bin/pnpm", "PNPM_HOME");
    let home = sandbox.root().join("home").display().to_string();

    let _ = run(
        &sandbox,
        "get",
        &instance(&serde_json::json!({"pnpmHome": home})),
    );

    assert_eq!(sandbox.recorded_env("bin/pnpm", "PNPM_HOME"), Some(home));
}

#[test]
fn reports_pnpm_failing() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/pnpm", 1);

    let output = run(&sandbox, "get", &instance(&serde_json::json!({})));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-pnpm-global: pnpm ls -g --json --depth 0 failed: "),
        "{stderr}"
    );
}

#[test]
fn reports_a_package_with_no_version() {
    let sandbox = listing();

    let output = run(
        &sandbox,
        "get",
        &instance(&serde_json::json!({"packages": [{"name": "tool"}]})),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-pnpm-global: tool has no version to pin"),
        "{stderr}"
    );
}

#[test]
fn reports_a_listing_it_cannot_read() {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/pnpm", "not json");

    let output = run(&sandbox, "get", &instance(&serde_json::json!({})));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-pnpm-global: couldn't read pnpm ls output: "),
        "{stderr}"
    );
}

/* The stub lists 1.0.0 however often pnpm installs, so the set finds the
 * package still off its pin afterwards. */
#[test]
fn reports_an_install_that_left_a_package_off_its_pin() {
    let sandbox = listing();

    let output = run(
        &sandbox,
        "set",
        &instance(&serde_json::json!({"packages": [{"name": "tool", "version": "2.0.0"}]})),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-pnpm-global: pnpm add left tool off its pinned version"),
        "{stderr}"
    );
}

/* The stub lists 1.0.0 however often pnpm installs, so the set fails after
 * the progress line before the install. */
#[test]
fn reports_the_install_to_dsc_as_progress() {
    let sandbox = listing();

    let output = run(
        &sandbox,
        "set",
        &instance(&serde_json::json!({"packages": [{"name": "tool", "version": "2.0.0"}]})),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": "dsc-pnpm-global: installing tool@2.0.0" })
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-pnpm-global")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
