//! Runs the built `dsc-winget-package` with a native stub for `winget` on
//! PATH. The stub writes no export file, so every check goes through
//! `winget list`, the path a failed or unreadable export takes. The stub's
//! exit code is one byte, so winget's "nothing installed" code can't be
//! stubbed: the library's tests cover what it means.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const WINGET: &str = "bin/winget";

/// The `winget list` arguments that ask after `id` from `source`.
fn list(id: &str, source: &str) -> [String; 8] {
    [
        "list",
        "--id",
        id,
        "--exact",
        "--source",
        source,
        "--accept-source-agreements",
        "--disable-interactivity",
    ]
    .map(str::to_owned)
}

/// A sandbox whose `winget` succeeds at everything, printing nothing.
fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(WINGET, "");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-winget-package"));
    command
        .args([operation, "--input", instance])
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

#[test]
fn reports_a_list_winget_lists_installed_as_in_its_desired_state() {
    let sandbox = fixture();

    let output = run(&sandbox, "test", r#"{"packages": ["Git.Git"]}"#);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

/* `set` runs on every apply, so a list already held must start no install:
 * winget runs only for the export and the one package's check. */
#[test]
fn sets_a_list_already_installed_without_installing() {
    let sandbox = fixture();

    let _ = run(&sandbox, "set", r#"{"packages": ["Git.Git"]}"#);

    assert_eq!(sandbox.runs(WINGET), 2);
}

#[test]
fn fails_when_winget_list_fails() {
    let sandbox = fixture();
    let args = list("Git.Git", "winget");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    sandbox.fail_when(WINGET, &args, 1);

    let output = run(&sandbox, "test", r#"{"packages": ["Git.Git"]}"#);

    assert!(!output.status.success());
}

/* winget export covers the winget source alone, so a Store list skips it. */
#[test]
fn asks_after_a_store_package_without_an_export() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        "test",
        r#"{"packages": ["9NRSP6BRXBZQ"], "source": "msstore"}"#,
    );

    assert_eq!(sandbox.runs(WINGET), 1);
}

#[test]
fn reports_an_uninstall_to_dsc_as_progress() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        "set",
        r#"{"packages": ["Git.Git"], "_exist": false}"#,
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": "dsc-winget-package: uninstalling Git.Git" })
    );
}

/* The stub's exit code reaches the message as winget's HRESULT would. */
#[test]
fn words_a_winget_list_failure_for_dsc() {
    let sandbox = fixture();
    let args = list("Git.Git", "winget");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    sandbox.fail_when(WINGET, &args, 1);

    let output = run(&sandbox, "test", r#"{"packages": ["Git.Git"]}"#);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-winget-package: winget list failed with 0x00000001: "),
        "{stderr}"
    );
}

/* The stub lists every package installed, before an uninstall and after. */
#[test]
fn words_a_package_winget_leaves_installed_for_dsc() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        "set",
        r#"{"packages": ["Git.Git"], "_exist": false}"#,
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-winget-package: winget left Git.Git installed"),
        "{stderr}"
    );
}

#[test]
fn words_a_failed_uninstall_for_dsc() {
    let sandbox = fixture();
    sandbox.fail_when(
        WINGET,
        &[
            "uninstall",
            "--id",
            "Git.Git",
            "--exact",
            "--source",
            "winget",
            "--silent",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
        1,
    );

    let output = run(
        &sandbox,
        "set",
        r#"{"packages": ["Git.Git"], "_exist": false}"#,
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-winget-package: winget uninstall --id Git.Git --exact --source winget --silent \
             --accept-source-agreements --disable-interactivity failed: "
        ),
        "{stderr}"
    );
}

/* PATH holds only the sandbox's empty `bin`. The export's failure only
 * sends the check to `winget list`, which reports it. */
#[cfg(not(windows))]
#[test]
fn words_no_winget_to_run_for_dsc() {
    let sandbox = Sandbox::new();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-winget-package"));
    command
        .args(["test", "--input", r#"{"packages": ["Git.Git"]}"#])
        .env("PATH", sandbox.root().join("bin"));

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-winget-package: couldn't run winget: "),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-winget-package")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
