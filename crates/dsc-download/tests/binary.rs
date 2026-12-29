//! Runs the built `dsc-download` on operations that never reach the internet,
//! with its install directory in a sandbox: what the binary wires together,
//! while the library's tests drive each decision through a fake network.

use gtbuchanan_test_utils::Sandbox;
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

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-download: give either sha256 or checksums, not both"),
        "{stderr}"
    );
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

#[test]
fn refuses_to_strip_a_bare_executable() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "test",
        &instance(
            &sandbox.root().join("tool"),
            &serde_json::json!({"stripComponents": 1, "executable": "tool"}),
        ),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-download: stripComponents can't apply to a bare executable"),
        "{stderr}"
    );
}

/* Nothing listens on port 9, so curl fails at once. */
#[test]
fn reports_a_download_curl_fails() {
    let sandbox = Sandbox::new();
    let mut instance: serde_json::Value = serde_json::from_str(&instance(
        &sandbox.root().join("tool"),
        &serde_json::json!({}),
    ))
    .expect("an instance");
    instance["url"] = serde_json::json!("https://127.0.0.1:9/tool.tar.gz");

    let output = run(&sandbox, "set", &instance.to_string());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .lines()
            .last()
            .is_some_and(|line| line.starts_with("dsc-download: curl failed: curl: ")),
        "{stderr}"
    );
}

/* A Windows path makes no file URL by prefixing `file://`. */
#[cfg(unix)]
#[test]
fn refuses_a_download_with_another_sha256() {
    let sandbox = Sandbox::new();
    let archive = sandbox.root().join("tool.tar.gz");
    fs::write(&archive, "abc").expect("an archive");
    let mut instance: serde_json::Value = serde_json::from_str(&instance(
        &sandbox.root().join("tool"),
        &serde_json::json!({}),
    ))
    .expect("an instance");
    instance["url"] = serde_json::json!(format!("file://{}", archive.display()));

    let output = run(&sandbox, "set", &instance.to_string());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-download: the download's sha256 is ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad, but aa was expected"
        ),
        "{stderr}"
    );
}

/// An instance downloading `url` into the sandbox's `tool`, its sha256 looked
/// up in the sums file at `checksums`.
fn summed(sandbox: &Sandbox, url: &str, checksums: &str) -> String {
    serde_json::json!({
        "url": url,
        "path": sandbox.root().join("tool"),
        "checksums": checksums,
    })
    .to_string()
}

#[test]
fn refuses_a_url_naming_no_file_to_look_up() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "set",
        &summed(
            &sandbox,
            "https://example.test/v1/",
            "https://example.test/sums",
        ),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-download: https://example.test/v1/ names no file to look up"),
        "{stderr}"
    );
}

/* A Windows path makes no file URL by prefixing `file://`. */
#[cfg(unix)]
#[test]
fn refuses_a_download_its_sums_file_lacks() {
    let sandbox = Sandbox::new();
    let sums = sandbox.root().join("sums.txt");
    fs::write(&sums, "aa  other.tar.gz\n").expect("a sums file");
    let checksums = format!("file://{}", sums.display());

    let output = run(&sandbox, "set", &summed(&sandbox, URL, &checksums));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = format!("dsc-download: {checksums} publishes no sha256 for tool.tar.gz");
    assert_eq!(stderr.lines().last(), Some(line.as_str()), "{stderr}");
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-download")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
