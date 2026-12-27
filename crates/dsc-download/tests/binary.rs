//! Runs the built `dsc-download` on operations that never reach the internet,
//! with its install directory in a sandbox: what the binary wires together,
//! while the library's tests drive each decision through a fake network.

use dotfiles_test_utils::Sandbox;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const URL: &str = "https://example.test/v1/tool.tar.gz";

/// An instance downloading `URL` into `path`, with `extra` properties.
fn instance(path: &Path, extra: &serde_json::Value) -> String {
    let mut instance = serde_json::json!({"url": URL, "path": path, "sha256": "aa"});
    if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
        instance.extend(extra.clone());
    }
    instance.to_string()
}

/// A sandbox holding an install of `URL` with the sha256 `aa`.
fn installed() -> Sandbox {
    let sandbox = Sandbox::new();
    let path = sandbox.root().join("tool");
    fs::create_dir_all(&path).expect("the install directory");
    let record = serde_json::json!({"url": URL, "digest": "aa"});
    fs::write(path.join(".download"), record.to_string()).expect("the record");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-download"));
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
fn tests_an_install_from_its_url_as_in_state() {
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
fn fails_on_an_instance_giving_both_sha256_and_checksums() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "test",
        &instance(
            &sandbox.root().join("tool"),
            &serde_json::json!({"checksums": "https://example.test/v1/checksums.txt"}),
        ),
    );

    assert!(!output.status.success());
}

/* The download fails at once on a port nothing listens on, after the
 * progress line that precedes it. */
#[test]
fn reports_the_download_to_dsc_as_progress() {
    let sandbox = Sandbox::new();
    let url = "https://127.0.0.1:9/tool.tar.gz";
    let mut instance: serde_json::Value = serde_json::from_str(&instance(
        &sandbox.root().join("tool"),
        &serde_json::json!({}),
    ))
    .expect("an instance");
    instance["url"] = serde_json::json!(url);

    let output = run(&sandbox, "set", &instance.to_string());

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": format!("dsc-download: downloading {url}") })
    );
}
