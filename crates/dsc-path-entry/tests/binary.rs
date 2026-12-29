//! Runs the built `dsc-path-entry` on operations that never write: what the
//! binary wires together, while the library's tests drive each decision
//! through a fake registry. Writing would change the registry of whatever
//! machine runs the suite, so no test does.

use std::process::{Command, Output};

fn run(operation: &str, instance: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dsc-path-entry"))
        .args([operation, "--input", instance])
        .output()
        .expect("the binary ran")
}

/// A user variable nothing sets, so reading it finds no entries.
#[cfg(windows)]
fn unset() -> String {
    format!("DotfilesPathEntryTest{}", std::process::id())
}

#[cfg(windows)]
#[test]
fn gets_an_entry_of_an_unset_variable_as_absent() {
    let instance = serde_json::json!({"variable": unset(), "entry": r"C:\wrappers"});

    let output = run("get", &instance.to_string());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_exist":false"#), "{stdout}");
}

#[cfg(not(windows))]
#[test]
fn reports_no_registry_off_windows() {
    let output = run("get", r#"{"entry":"C:\\wrappers"}"#);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-path-entry: can't read Path: only Windows keeps environment variables in a registry"
        ),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let output = Command::new(env!("CARGO_BIN_EXE_dsc-path-entry"))
        .arg("manifest")
        .output()
        .expect("the binary ran");
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
