//! Runs the built `dsc-github-release-asset` on operations that never reach
//! GitHub, or against a stub curl, with its install directory in a sandbox: what the binary wires
//! together, while the library's tests drive each decision through a fake
//! GitHub.

use gtbuchanan_test_utils::Sandbox;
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

/* A stub curl answers the releases API and every download alike, so the
 * install fails on what it fetched, after the progress line before it. On
 * Windows the install's fetches run System32's curl by full path, so no
 * stub on PATH stands in for it. */
#[cfg(not(windows))]
#[test]
fn reports_the_download_to_dsc_as_progress() {
    let sandbox = Sandbox::new();
    let release = serde_json::json!({
        "immutable": true,
        "assets": [{
            "name": "tool.tar.gz",
            "browser_download_url": "https://example.test/tool.tar.gz",
            "digest": "sha256:aa",
        }],
    });
    let _ = sandbox.answering_stub("bin/curl", &release.to_string());
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset"));
    command
        .args([
            "set",
            "--input",
            &instance(&sandbox.root().join("tool"), &serde_json::json!({})),
        ])
        .env("PATH", sandbox.path_with("bin"));

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({
            "info": "dsc-github-release-asset: downloading tool.tar.gz from owner/tool 1.0.0"
        })
    );
}

/* On Windows the install's fetches run System32's curl by full path, so no
 * stub on PATH stands in for it. */
#[cfg(not(windows))]
#[test]
fn warns_dsc_when_github_cannot_be_reached() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/curl", 6);
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset"));
    command
        .args([
            "test",
            "--input",
            &instance(&sandbox.root().join("tool"), &serde_json::json!({})),
        ])
        .env("PATH", sandbox.path_with("bin"));

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first["warn"].as_str(),
        Some(
            "dsc-github-release-asset: couldn't fetch owner/tool's 1.0.0 release: couldn't fetch https://api.github.com/repos/owner/tool/releases/tags/1.0.0: "
        ),
        "{stderr}"
    );
}

/// A sandbox whose `bin/curl` keeps its standard input in `curl.stdin` and
/// answers with a release serving `tool.tar.gz`.
#[cfg(not(windows))]
fn recording_curl() -> Sandbox {
    let sandbox = Sandbox::new();
    let stdin = sandbox.root().join("curl.stdin");
    let release = serde_json::json!({
        "immutable": true,
        "assets": [{
            "name": "tool.tar.gz",
            "browser_download_url": "https://example.test/tool.tar.gz",
            "digest": "sha256:aa",
        }],
    });
    let _ = sandbox.recording_stub(
        "bin/curl",
        &format!("cat > '{}'\nprintf '%s' '{release}'", stdin.display()),
    );
    sandbox
}

/// `dsc-github-release-asset test` on a missing install, which asks GitHub,
/// with `token` as `GH_TOKEN` and nothing else that could serve as one.
#[cfg(not(windows))]
fn test_with(sandbox: &Sandbox, token: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset"));
    command
        .args([
            "test",
            "--input",
            &instance(&sandbox.root().join("tool"), &serde_json::json!({})),
        ])
        .env("PATH", sandbox.path_with("bin"))
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN");
    if let Some(token) = token {
        command.env("GH_TOKEN", token);
    }
    sandbox.output(&mut command)
}

/* On Windows the fetches run System32's curl by full path, so no stub on
 * PATH stands in for it. */
#[cfg(not(windows))]
#[test]
fn hands_curl_the_token_on_its_standard_input() {
    let sandbox = recording_curl();

    let _ = test_with(&sandbox, Some("t0k3n"));

    assert_eq!(
        sandbox.read("curl.stdin").as_deref().map(str::trim_end),
        Some("Authorization: Bearer t0k3n")
    );
}

#[cfg(not(windows))]
#[test]
fn keeps_the_token_out_of_curls_arguments() {
    let sandbox = recording_curl();

    let _ = test_with(&sandbox, Some("t0k3n"));

    let args = sandbox.recorded_args("bin/curl").unwrap_or_default();
    assert!(!args.iter().any(|arg| arg.contains("t0k3n")), "{args:?}");
}

#[cfg(not(windows))]
#[test]
fn sends_no_header_from_standard_input_without_a_token() {
    let sandbox = recording_curl();

    let _ = test_with(&sandbox, None);

    let args = sandbox.recorded_args("bin/curl").unwrap_or_default();
    assert!(!args.iter().any(|arg| arg == "@-"), "{args:?}");
}

/* A token past the pipe's 64 KiB buffer holds the write until curl reads
 * it, so a curl that fails without reading ends the write with a broken
 * pipe every time, where a short one only races it. */
#[cfg(not(windows))]
#[test]
fn reports_curl_failing_before_it_reads_the_token() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/curl", 22);

    let output = test_with(&sandbox, Some(&"t".repeat(100_000)));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("release: couldn't fetch https://api.github.com/"),
        "{stderr}"
    );
}

/// Runs `operation` on the instance for `tool` with `extra` properties,
/// `bin` first on PATH and no token, so a CI runner's `GITHUB_TOKEN` stays
/// out of what the stubs see.
#[cfg(not(windows))]
fn run_stubbed(sandbox: &Sandbox, operation: &str, extra: &serde_json::Value) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset"));
    command
        .args([
            operation,
            "--input",
            &instance(&sandbox.root().join("tool"), extra),
        ])
        .env("PATH", sandbox.path_with("bin"))
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN");
    String::from_utf8_lossy(&sandbox.output(&mut command).stderr).into_owned()
}

#[cfg(not(windows))]
#[test]
fn refuses_to_install_when_github_cannot_be_reached() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/curl", 6);

    let stderr = run_stubbed(&sandbox, "set", &serde_json::json!({}));

    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-github-release-asset: GitHub can't be reached, and the desired build isn't installed"
        ),
        "{stderr}"
    );
}

#[cfg(not(windows))]
#[test]
fn refuses_a_release_without_the_asset() {
    let sandbox = Sandbox::new();
    let release = serde_json::json!({"immutable": true, "assets": []});
    let _ = sandbox.answering_stub("bin/curl", &release.to_string());

    let stderr = run_stubbed(&sandbox, "set", &serde_json::json!({}));

    assert_eq!(
        stderr.lines().last(),
        Some("dsc-github-release-asset: the release has no asset named tool.tar.gz"),
        "{stderr}"
    );
}

#[cfg(not(windows))]
#[test]
fn refuses_a_build_other_than_the_pinned_one() {
    let sandbox = Sandbox::new();
    let release = serde_json::json!({
        "immutable": true,
        "assets": [{
            "name": "tool.tar.gz",
            "browser_download_url": "https://example.test/tool.tar.gz",
            "digest": "sha256:aa",
        }],
    });
    let _ = sandbox.answering_stub("bin/curl", &release.to_string());

    let stderr = run_stubbed(&sandbox, "set", &serde_json::json!({"digest": "bb"}));

    assert_eq!(
        stderr.lines().last(),
        Some("dsc-github-release-asset: GitHub serves a build with sha256 aa, not the pinned bb"),
        "{stderr}"
    );
}

#[test]
fn refuses_a_check_interval_that_is_no_duration() {
    let sandbox = Sandbox::new();

    let output = run(
        &sandbox,
        "test",
        &instance(
            &sandbox.root().join("tool"),
            &serde_json::json!({"checkEvery": "soon"}),
        ),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            r#"dsc-github-release-asset: checkEvery "soon" isn't a duration: expected number at 0"#
        ),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox
        .output(Command::new(env!("CARGO_BIN_EXE_dsc-github-release-asset")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
