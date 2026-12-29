//! Runs the built `dsc-ps-module` on operations that never reach the feed,
//! with `HOME` in a sandbox: what the binary wires together, while the
//! library's tests drive each decision through a fake feed and pwsh.

/* Windows puts the module root under the Documents known folder, which a test
 * can't point at a sandbox. */
#![cfg(not(windows))]

use gtbuchanan_test_utils::Sandbox;
use std::fs;
use std::process::{Command, Output};

/// An instance keeping `tool` 1.0.0 installed from the Gallery.
const INSTANCE: &str = r#"{"modules":[{"name":"tool","version":"1.0.0"}]}"#;

/// A sandbox whose module root records `tool` 1.0.0 from the Gallery.
fn installed() -> Sandbox {
    let sandbox = Sandbox::new();
    let module = sandbox
        .root()
        .join(".local/share/powershell/Modules/tool/1.0.0");
    fs::create_dir_all(&module).expect("the module directory");
    fs::write(
        module.join("PSGetModuleInfo.xml"),
        r#"<Objs><Obj><MS><S N="Repository">PSGallery</S></MS></Obj></Objs>"#,
    )
    .expect("the record");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-ps-module"));
    command
        .args([operation, "--input", INSTANCE])
        .env("HOME", sandbox.root());
    sandbox.output(&mut command)
}

#[test]
fn tests_a_module_recorded_from_its_repository_as_in_state() {
    let sandbox = installed();

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn gets_a_module_without_a_record_as_missing() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""missing":[{"name":"tool","version":"1.0.0"}]"#),
        "{stdout}"
    );
}

/// Runs `set` with the feed's every answer `entry`, by a stub curl first on
/// PATH, and returns its stderr.
fn set_against(entry: &str) -> String {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/curl", entry);
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-ps-module"));
    command
        .args(["set", "--input", INSTANCE])
        .env("HOME", sandbox.root())
        .env("PATH", sandbox.path_with("bin"));
    String::from_utf8_lossy(&sandbox.output(&mut command).stderr).into_owned()
}

#[test]
fn reports_no_home() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-ps-module"));
    command
        .args(["get", "--input", INSTANCE])
        .env_remove("HOME");

    let output = command.output().expect("the binary runs");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-ps-module: HOME isn't set"),
        "{stderr}"
    );
}

#[test]
fn refuses_a_feed_hashing_with_another_algorithm() {
    let stderr = set_against(
        r#"<entry xmlns:d="d"><d:PackageHashAlgorithm>SHA256</d:PackageHashAlgorithm></entry>"#,
    );

    assert_eq!(
        stderr.lines().last(),
        Some(r#"dsc-ps-module: the feed hashes with "SHA256", where SHA512 is expected"#),
        "{stderr}"
    );
}

#[test]
fn refuses_a_feed_publishing_no_hash() {
    let stderr = set_against(
        r#"<entry xmlns:d="d"><d:PackageHashAlgorithm>SHA512</d:PackageHashAlgorithm></entry>"#,
    );

    assert_eq!(
        stderr.lines().last(),
        Some("dsc-ps-module: the feed publishes no hash"),
        "{stderr}"
    );
}

#[test]
fn refuses_a_module_whose_dependency_the_run_leaves_out() {
    let stderr = set_against(
        r#"<entry xmlns:d="d"><d:Dependencies>other:[1.0.0, ):</d:Dependencies><d:PackageHash>qg==</d:PackageHash><d:PackageHashAlgorithm>SHA512</d:PackageHashAlgorithm></entry>"#,
    );

    assert_eq!(
        stderr.lines().last(),
        Some("dsc-ps-module: tool depends on other, which this run doesn't install"),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-ps-module")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
